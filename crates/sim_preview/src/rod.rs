//! Shore fishing controls and tackle shared with autonomous anglers.

mod catch;
use catch::Catches;
use bevy::{light::NotShadowCaster, prelude::*};
use bevy_egui::egui;
use sim_core::angling::{Angling, Bait, Fish, Kind, Phase, Play, STANDS, Slip, tally};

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
        Strike {
            t: 0.,
            nibbles,
            take,
            window,
        }
    }

    pub fn step(&mut self, dt: f32) -> Option<Play> {
        self.t += dt;
        (self.t > self.take + self.window).then_some(Play::Missed(Slip::Late))
    }

    pub fn strike(&self) -> Play {
        if self.t < self.take {
            Play::Missed(Slip::Early)
        } else if self.t <= self.take + self.window {
            Play::Hooked
        } else {
            Play::Missed(Slip::Late)
        }
    }

    /// How promptly a strike now would go in: 1 as the float vanishes,
    /// 0 as the fish lets go. A quick strike sets the hook deeper.
    pub fn set(&self) -> f32 {
        (1. - (self.t - self.take) / self.window).clamp(0., 1.)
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
            .map_or(0., |&n| {
                0.35 * (std::f32::consts::PI * (self.t - n) / NIBBLE).sin()
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Move {
    Dart,
    Dive,
    Leap,
}

impl Move {
    fn of(kind: Kind) -> Self {
        match kind {
            Kind::Char => Self::Leap,
            Kind::Cod | Kind::Flounder | Kind::Sculpin => Self::Dive,
            Kind::Greenling | Kind::Rockfish => Self::Dart,
        }
    }
}

/// The fight. One hand cranks, the other leans the rod.
///
/// A hooked fish runs out and to one side. Cranking against a run strains
/// the line; letting go gives it line and lets it go where it likes.
/// Leaning the rod against the run turns the fish: it takes less line,
/// stays out of the kelp and tires sooner. Between runs a tight line
/// leads the fish wherever the rod leans.
#[derive(Clone, Debug)]
pub struct Reel {
    pub t: f32,
    pub line: f32,
    pub tension: f32,
    slack: f32,
    fight: f32,
    movement: Move,
    seed: u64,
    start: f32,
    end: f32,
    runs: u32,
    end_of_last_run: f32,
    /// Where the fish is across the water, -1 to 1 along the bank.
    pub side: f32,
    /// Which way this run goes.
    heading: f32,
    /// 1 fresh, 0 spent.
    pub stamina: f32,
    /// Where the rod leans, -1 to 1.
    pub lean: f32,
    /// The side the kelp bed lies on.
    kelp: f32,
    /// Seconds the line has been in the kelp.
    fouled: f32,
    /// How well the hook was set, 0 to 1.
    set: f32,
    /// The strain never went into the red and the kelp never had it.
    clean: bool,
}

const TELL: f32 = 0.55;
const SLACK: f32 = 0.1;
/// Past this the fish is in the weed.
const KELP: f32 = 0.8;
/// Close to the bank the bed thins out.
const KELP_LINE: f32 = 0.25;
/// Seconds in the kelp before the line is wound round a stalk for good.
const FOUL: f32 = 2.6;
const SPENT: f32 = 0.15;

/// What to do just now, in words and as a lean along the bank.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    text: &'static str,
    color: egui::Color32,
    lean: f32,
}

impl Cue {
    fn plain(text: &'static str, color: egui::Color32) -> Self {
        Cue { text, color, lean: 0. }
    }

    fn reel(&self) -> bool {
        self.text.contains("Reel") || self.text.contains("bring")
    }
}

impl Reel {
    /// `kelp` is the side of the bed, `set` how cleanly the strike went in.
    pub fn new(fish: &Fish, kelp: f32, set: f32) -> Self {
        let mut reel = Reel {
            t: 0.,
            line: 1.,
            tension: 0.25,
            slack: 0.,
            fight: f32::from(fish.fight) / 100.,
            movement: Move::of(fish.kind),
            seed: fish.seed ^ 0x7ee1,
            start: 0.,
            end: 1.4,
            runs: 0,
            end_of_last_run: 0.,
            side: 0.,
            heading: -kelp.signum(),
            stamina: 1.,
            lean: 0.,
            kelp: kelp.signum(),
            fouled: 0.,
            set: set.clamp(0., 1.),
            clean: true,
        };
        reel.next_run();
        reel
    }

    fn next_run(&mut self) {
        let (rest, duration) = match self.movement {
            Move::Dart => (1.2, 0.65),
            Move::Dive => (1.8, 1.25),
            Move::Leap => (1.5, 0.9),
        };
        self.start = self.end + rest + roll(&mut self.seed) * 2.;
        self.end = self.start + duration + roll(&mut self.seed) * 0.6 * self.fight;
        let pick = roll(&mut self.seed);
        self.heading = match self.movement {
            // Bottom fish know where the weed is.
            Move::Dive if pick < 0.8 => self.kelp,
            Move::Dive => -self.kelp,
            // A darting fish zigzags.
            Move::Dart if pick < 0.75 => -self.heading,
            _ => self.heading,
        };
        if self.spent() {
            // Nothing left: it comes in on its side.
            self.start += 600.;
            self.end += 600.;
        }
    }

    fn running(&self) -> bool {
        self.t >= self.start
    }

    fn turning(&self) -> bool {
        (self.start - TELL..self.start).contains(&self.t)
    }

    /// A run that goes somewhere along the bank. A jump comes straight in.
    fn lateral(&self) -> bool {
        self.movement != Move::Leap
    }

    /// How far the fish has turned away to run, 0 to 1.
    pub fn bolt(&self) -> f32 {
        if self.running() {
            1.
        } else if self.turning() {
            (self.t - (self.start - TELL)) / TELL
        } else if self.runs > 0 {
            (1. - (self.t - self.end_of_last_run) / 0.35).clamp(0., 1.)
        } else {
            0.
        }
    }

    /// Which way the fish is going, or about to go, along the bank.
    pub fn heading(&self) -> f32 {
        if self.lateral() { self.heading } else { 0. }
    }

    fn progress(&self) -> f32 {
        ((self.t - self.start) / (self.end - self.start)).clamp(0., 1.)
    }

    // The first break for open water is the strongest. Later runs still
    // threaten the line but cost less ground, and a fish that has been
    // made to work for its line has less to give.
    fn strength(&self) -> f32 {
        self.fight * (0.3 + 0.7 * self.stamina) / (1. + 0.3 * self.runs as f32)
    }

    fn recovering(&self) -> bool {
        self.runs > 0 && self.t - self.end_of_last_run < 1.15
    }

    pub fn spent(&self) -> bool {
        self.stamina < SPENT
    }

    pub fn in_kelp(&self) -> bool {
        self.side * self.kelp > KELP && self.line > KELP_LINE
    }

    /// The side the kelp is on, or 0 once the fish is inside the bed.
    pub fn kelp(&self) -> f32 {
        if self.line > KELP_LINE { self.kelp } else { 0. }
    }

    /// How close the line is to being wound into the kelp, 0 to 1.
    pub fn fouling(&self) -> f32 {
        (self.fouled / FOUL).clamp(0., 1.)
    }

    pub fn clean(&self) -> bool {
        self.clean
    }

    pub fn set_words(&self) -> Option<(&'static str, egui::Color32)> {
        if self.t > 1.6 {
            None
        } else if self.set > 0.66 {
            Some(("Hooked solid!", GOOD))
        } else if self.set < 0.25 {
            Some(("Only lightly hooked. Keep it tight.", WARN))
        } else {
            None
        }
    }

    fn cue(&self, reeling: bool) -> Cue {
        // Separate release and resume thresholds keep the cue from flickering.
        let high = if reeling { 0.72 } else { 0.41 };
        let low = if reeling { 0.36 } else { 0.19 };
        let away = Cue { text: "", color: WARN, lean: -self.kelp };
        let near_kelp = self.line > KELP_LINE && self.side * self.kelp > 0.3;
        if self.in_kelp() {
            return if self.tension < SLACK {
                Cue { text: "In the kelp! Reel a touch, lead it out", color: BAD, ..away }
            } else {
                Cue { text: "In the kelp! Lead it out", color: BAD, ..away }
            };
        }
        let lateral = self.lateral() && (self.turning() || self.running());
        let against = if lateral { -self.heading } else if near_kelp { -self.kelp } else { 0. };
        let (text, color) = if self.tension < SLACK {
            ("Slack! Reel", WARN)
        } else if self.running() && self.movement == Move::Leap {
            ("Jump! Reel", GOOD)
        } else if self.tension > high {
            ("Ease off", WARN)
        } else if self.turning() || self.running() {
            match self.movement {
                Move::Leap => ("Jump coming! Reel", GOOD),
                _ if self.tension < low => ("Reel", GOOD),
                _ if self.turning() => ("Run coming! Ease off, lean against it", WARN),
                Move::Dive => ("Diving! Ease off, turn it", BAD),
                Move::Dart => ("Darting! Ease off, turn it", BAD),
            }
        } else if self.spent() {
            ("Spent! Reel, bring it in", GOOD)
        } else if self.recovering() {
            ("Tiring! Reel", GOOD)
        } else if near_kelp {
            ("Reel, and lead it off the kelp", GOOD)
        } else {
            ("Reel", GOOD)
        };
        Cue { text, color, lean: against }
    }

    fn grace(&self) -> f32 {
        (2.6 - 1.2 * self.fight) * (0.7 + 0.6 * self.set)
    }

    /// How close the hook is to shaking loose, 0 to 1.
    pub fn loosening(&self) -> f32 {
        (self.slack / self.grace()).clamp(0., 1.)
    }

    pub fn step(&mut self, dt: f32, reeling: bool, lean: f32) -> Option<Play> {
        self.t += dt;
        self.lean = lean.clamp(-1., 1.);
        if self.t >= self.end {
            self.end_of_last_run = self.end;
            self.runs += 1;
            self.next_run();
        }
        let f = self.strength();
        let running = self.running();
        let lateral = running && self.lateral();
        // 1 with the rod hard against the run, -1 following it.
        let against = if lateral { -self.lean * self.heading } else { 0. };
        let turn = against.max(0.);
        let tight = ((self.tension - SLACK) / 0.3).clamp(0., 1.);
        // A burst of speed as the fish straightens out, then a glide.
        // Keeping the crank down brakes the run at the cost of strain.
        let surge = (self.progress() * std::f32::consts::PI).sin().max(0.);
        let drag = (0.035 + 0.25 * f) * (0.4 + surge) * (1. - 0.4 * turn * tight);
        let reel_in = if self.spent() { -0.3 } else { -0.16 * (1.1 - 0.4 * f) };
        let (mut line, mut tension) = match (running, self.movement, reeling) {
            // A jumping char comes toward the bank. Pick up line before it splashes down.
            (true, Move::Leap, true) => (-0.25, 0.04),
            (true, Move::Leap, false) => (0., -0.95),
            (true, _, true) => (drag * 0.23, 0.1 + 1.02 * f),
            // Side strain holds the line tight without the crank.
            (true, _, false) => (drag, -0.3 + 0.24 * against),
            (false, _, true) if self.recovering() => (-0.24, 0.12),
            (false, _, true) => (reel_in, 0.06 + 0.3 * f),
            (false, _, false) => (0.008, -0.55),
        };
        let fouled = self.in_kelp();
        if fouled {
            self.fouled += dt;
            self.clean = false;
            if reeling {
                // Nothing comes through the weed, and the stalks saw at the line.
                line = line.max(0.);
                tension = tension.max(0.4);
            }
        } else {
            self.fouled = (self.fouled - dt * 0.4).max(0.);
        }
        // Where the fish goes along the bank.
        let across = if lateral {
            self.heading * (0.28 + 0.3 * f) * (0.3 + surge) * (1. - 0.8 * turn * tight.max(0.35))
                * if against < 0. { 1.25 } else { 1. }
        } else if running {
            0.
        } else {
            // A tight line leads a resting fish; a slack one leads nothing.
            self.lean * 0.45 * tight.max(if fouled { 0.6 } else { 0.15 })
        };
        self.side = (self.side + across * dt).clamp(-1., 1.);
        // Work done against the rod is what tires it.
        let work = if running { 0.1 + 0.32 * turn } else if reeling { 0.05 } else { 0.01 };
        self.stamina = (self.stamina - dt * work * tight / (0.5 + 1.5 * self.fight)).max(0.);
        self.line = (self.line + line * dt).min(1.);
        self.tension = (self.tension + tension * dt).max(0.);
        if self.tension > 0.8 {
            self.clean = false;
        }
        if self.tension < SLACK {
            self.slack += dt * if running { 2. } else { 1. };
        } else {
            self.slack = (self.slack - dt * 0.5).max(0.);
        }
        if self.tension >= 1. || self.fouled > FOUL {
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

/// The game in progress, shared between the controls and the world.
#[derive(Clone, Debug)]
pub(crate) struct Game {
    who: usize,
    seed: u64,
    stage: Stage,
    /// The answer already sent to the island.
    sent: Option<Play>,
    /// How cleanly the strike went in, kept for the fight.
    set: f32,
    /// How it ended, in the player's terms.
    verdict: Option<(String, egui::Color32)>,
    /// Pull back from the catch as the player winds up for another cast.
    backswing: f32,
}

/// The kelp lies east of one stand and west of the next.
fn kelp_side(stand: u8) -> f32 {
    if stand % 2 == 0 { 1. } else { -1. }
}

/// Half the width of water a hooked fish can range over, in metres.
const REACH: f32 = 4.2;

const SKY: egui::Color32 = egui::Color32::from_rgb(28, 40, 52);
const GOOD: egui::Color32 = egui::Color32::from_rgb(120, 210, 150);
const WARN: egui::Color32 = egui::Color32::from_rgb(255, 208, 114);
const BAD: egui::Color32 = egui::Color32::from_rgb(235, 100, 90);

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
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

/// The line's strain with its two ends named: too little shakes the hook
/// loose, too much parts the line.
fn strain(ui: &mut egui::Ui, value: f32, colour: egui::Color32) {
    ui.horizontal(|ui| {
        ui.add_sized([64., 16.], egui::Label::new("Line"));
        let width = (ui.available_width() - 8.).clamp(80., 280.);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 16.), egui::Sense::hover());
        let p = ui.painter_at(rect);
        let x = |v: f32| rect.left() + rect.width() * v;
        let zone = |a: f32, b: f32| {
            egui::Rect::from_x_y_ranges(x(a)..=x(b), rect.y_range())
        };
        p.rect_filled(rect, 3., egui::Color32::from_gray(40));
        p.rect_filled(zone(0., SLACK), 3., WARN.gamma_multiply(0.3));
        p.rect_filled(zone(0.8, 1.), 3., BAD.gamma_multiply(0.38));
        let font = egui::FontId::proportional(10.);
        let faint = egui::Color32::from_gray(200);
        p.text(egui::pos2(x(SLACK) + 3., rect.center().y), egui::Align2::LEFT_CENTER, "slack", font.clone(), faint);
        p.text(rect.right_center() - egui::vec2(3., 0.), egui::Align2::RIGHT_CENTER, "snaps", font, faint);
        let at = x(value.clamp(0., 1.));
        p.rect_filled(
            egui::Rect::from_x_y_ranges(at - 3.0..=at + 3., rect.y_range()),
            2.,
            colour,
        );
    });
}

/// A tap casts straight ahead. Hold through the backswing to sweep from
/// the kelp to open water and back, then release at the desired spot.
fn cast_aim(seconds: f64) -> i8 {
    let phase = ((seconds - 0.25).max(0.) / 1.3).rem_euclid(4.);
    ((1. - (phase - 1.).abs()).max(phase - 4.) * 100.).round() as i8
}

fn aim_pad(ui: &mut egui::Ui, aim: i8, direction: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.), egui::Sense::hover());
    let x = |value: f32| rect.center().x + direction * value * (rect.width() - 4.) / 200.;
    let p = ui.painter();
    p.rect_filled(rect, 4., SKY);
    for (lo, hi, label, color) in [
        (-100., -55., "Char", GOOD),
        (55., 80., "Cod", WARN),
        (80., 100., "!", BAD),
    ] {
        let zone = egui::Rect::from_two_pos(egui::pos2(x(lo), rect.top()), egui::pos2(x(hi), rect.bottom()));
        p.rect_filled(zone, 2., color.gamma_multiply(0.24));
        p.text(zone.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(12.), color);
    }
    let at = x(f32::from(aim));
    p.vline(at, rect.y_range(), egui::Stroke::new(2_f32, egui::Color32::WHITE));
}

fn cast_side(g: &Angling) -> f32 {
    kelp_side(g.stand) * f32::from(g.aim) / 100.
}

/// Controls stay still below the cast. The moving cue follows the actual
/// float, so a run doesn't drag a held button out from under the pointer.
pub fn bank(
    ctx: &egui::Context,
    v: &mut View,
    feed: &Feed,
    project: impl Fn(Vec3) -> Option<egui::Pos2>,
) {
    let f = &feed.view;
    let Some((i, g)) = f
        .fishing
        .hand
        .and_then(|i| Some((i, f.poses.get(i)?.angling?)))
    else {
        v.rod_game = None;
        return;
    };
    if v.menu.is_some() {
        return;
    }
    let n = first(&feed.data.people[i].name);
    let screen = ctx.available_rect();
    let water = world(g.spot.float).with_y(water::surface_height(f.minute));
    // Never chase the framing with the held reel button.
    let width = 280_f32.min(screen.width());
    let pos = egui::pos2(screen.center().x, (screen.bottom() - 204.).max(screen.top()));
    let mut cue = None;
    // Left and right are the player's, whichever way the lens looks.
    let along = (water - stand_point(feed, &g)).with_y(0.).normalize_or_zero().cross(Vec3::Y);
    // Seen nearly end on, keep the last answer instead of flickering.
    let key = egui::Id::new("shore mirror");
    let mut mirror = ctx.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
    if let (Some(a), Some(b)) = (project(water), project(water + along * 4.))
        && (b.x - a.x).abs() > 6.
    {
        mirror = b.x < a.x;
        ctx.data_mut(|d| d.insert_temp(key, mirror));
    }
    egui::Area::new(egui::Id::new("shore controls"))
        .pivot(egui::Align2::CENTER_TOP)
        .fixed_pos(pos)
        .movable(false)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(crate::theme::NIGHT.gamma_multiply(0.92))
                .corner_radius(10)
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.set_width(width - 20.);
                    ui.horizontal(|ui| {
                        ui.strong(format!(
                            "{n}  ·  Cast {}  ·  {} in creel",
                            g.casts, g.landed
                        ));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Give back").clicked() {
                                v.join = false;
                                let _ = feed.input.try_send(Cmd::Rod(RodCmd::Drop(i)));
                            }
                        });
                    });
                    if matches!(g.phase, Phase::Bite | Phase::Reel)
                        && let Some(fish) = g.fish
                    {
                        cue = Some(play(ui, feed, i, &g, fish, &mut v.rod_game, mirror));
                        return;
                    }
                    // Keep the finished fight only to say how it went.
                    let over = matches!(g.phase, Phase::Landed | Phase::Lost);
                    if !over || v.rod_game.as_ref().is_some_and(|game| game.who != i) {
                        v.rod_game = None;
                    }
                    let verdict = v.rod_game.as_ref().and_then(|game| game.verdict.clone());
                    if f.fishing.skipping {
                        ui.label("Watching for a bite…");
                    } else if over {
                        if g.phase == Phase::Landed
                            && let Some(fish) = g.fish
                        {
                            ui.colored_label(GOOD, format!("Landed {}!", fish.words()));
                            if let Some((words, color)) = verdict {
                                ui.colored_label(color, words);
                            }
                        } else if let Some((words, color)) = verdict {
                            ui.colored_label(color, words);
                        } else {
                            ui.colored_label(
                                WARN,
                                match g.slip {
                                    Some(Slip::Early) => "Too soon! Wait for the float to vanish.",
                                    Some(Slip::Slack) => "Slack line! Keep a little tension.",
                                    Some(Slip::Snapped) => "Line snapped! Ease off on a run.",
                                    _ => "Too late! The fish took the bait.",
                                },
                            );
                        }
                        if let Some(why) = g.recast_block(f.minute, Bait::Scrap) {
                            ui.label(why);
                        } else {
                            ui.label(format!(
                                "Hold bait to aim  ·  {} min left",
                                g.until.saturating_sub(f.minute)
                            ));
                            let mut aim = 0;
                            ui.horizontal(|ui| {
                                for (bait, label) in [
                                    (Bait::Scrap, "Scrap\nQuick bite"),
                                    (Bait::Whole, "Whole bait\nBigger fish"),
                                ] {
                                    let allowed = g.recast_block(f.minute, bait).is_none();
                                    let button = egui::Button::new(label)
                                        .sense(egui::Sense::click_and_drag())
                                        .min_size(egui::vec2(120., 36.));
                                    let response = ui.add_enabled(allowed, button).on_hover_text(
                                        if bait == Bait::Whole {
                                            "Takes longer. You might run out of time."
                                        } else {
                                            "A smaller fish in a few minutes."
                                        },
                                    );
                                    let release = response.clicked() || response.drag_stopped();
                                    if allowed && (response.is_pointer_button_down_on() || release) {
                                        let now = ui.input(|i| i.time);
                                        let start = ui.data_mut(|d| {
                                            *d.get_temp_mut_or_insert_with(response.id.with("cast"), || now)
                                        });
                                        if let Some(game) = &mut v.rod_game {
                                            game.backswing = crate::style::fade(0.1, 0.6, (now - start) as f32);
                                        }
                                        aim = cast_aim(now - start);
                                        if release {
                                            let _ = feed.input.try_send(Cmd::Rod(RodCmd::Recast(i, bait, aim)));
                                        }
                                        ui.ctx().request_repaint();
                                    }
                                    if !response.is_pointer_button_down_on() {
                                        ui.data_mut(|d| d.remove::<f64>(response.id.with("cast")));
                                    }
                                }
                            });
                            let bed = kelp_side(g.stand);
                            aim_pad(ui, aim, if mirror { -bed } else { bed });
                            if let Some(at) = project(water + along * (REACH * bed * f32::from(aim) / 100.)) {
                                let p = ctx.layer_painter(egui::LayerId::background()).with_clip_rect(screen);
                                let color = if aim > 80 { BAD } else if aim >= 55 { WARN } else { GOOD };
                                p.circle_stroke(at, 12., egui::Stroke::new(4_f32, SKY));
                                p.circle_stroke(at, 12., egui::Stroke::new(2_f32, color));
                                p.circle_filled(at, 3., color);
                            }
                        }
                    } else {
                        ui.label(watching(n, &g));
                        if g.phase != Phase::Pack && ui.button("Skip to the bite").clicked() {
                            let _ = feed.input.try_send(Cmd::Rod(RodCmd::Skip));
                        }
                    }
                    note(ui, &f.fishing, i);
                });
        });
    if let (Some(cue), Some(game)) = (cue, &v.rod_game) {
        let color = cue.color;
        let text = match cue.lean {
            lean if lean == 0. => cue.text.to_string(),
            lean if (lean > 0.) != mirror => format!("{}  →", cue.text),
            _ => format!("←  {}", cue.text),
        };
        let size = crate::cast::ground_scale(1.24, v.span, false, v.follow);
        let float = tackle(feed, &g, 0., 0., size, Some(game)).float;
        let Some(at) = project(float.with_y(float.y.max(water.y))) else {
            return;
        };
        let p = ctx
            .layer_painter(egui::LayerId::background())
            .with_clip_rect(screen);
        let (t, strength) = match &game.stage {
            Stage::Strike(s) => (s.t, s.dip()),
            Stage::Reel(r) => (r.t, if r.running() { 1. } else { 0.35 }),
        };
        for offset in [0., 0.5] {
            let k = (t * 1.1 + offset).fract();
            let radius = 6. + k * (14. + strength * 15.);
            p.add(egui::Shape::ellipse_stroke(
                at,
                egui::vec2(radius, radius * 0.48),
                egui::Stroke::new(1.7_f32, color.linear_multiply(1. - k)),
            ));
        }
        let center = at - egui::vec2(0., 34.);
        let galley = p.layout_no_wrap(text.into(), egui::FontId::proportional(16.), color);
        let bounds = egui::Rect::from_center_size(center, galley.size());
        p.rect_filled(bounds.expand2(egui::vec2(9., 4.)), 8., SKY);
        p.galley(bounds.min, galley, color);
    }
}

fn rod_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add_sized(
        [260., 32.],
        // Keep the press when a small movement turns a click into a drag.
        egui::Button::new(egui::RichText::new(label).size(17.))
            .sense(egui::Sense::click_and_drag()),
    )
}

#[test]
fn reel_holds_through_pointer_drift_until_release() {
    use egui::{Event, PointerButton, pos2};
    let ctx = egui::Context::default();
    let frame = |time, events| {
        let mut held = false;
        let _ = ctx.run(egui::RawInput { time: Some(time), events, ..default() }, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                held = rod_button(ui, "Reel").is_pointer_button_down_on();
            });
        });
        held
    };
    let start = pos2(50., 22.);
    let outside = pos2(75., 70.);
    let mouse = |pos, pressed| Event::PointerButton {
        pos, button: PointerButton::Primary, pressed, modifiers: default(),
    };
    assert!(!frame(0., vec![Event::PointerMoved(start)]));
    assert!(frame(0.1, vec![mouse(start, true)]));
    assert!(frame(0.8, vec![]));
    assert!(frame(1., vec![Event::PointerMoved(outside)]));
    assert!(!frame(1.1, vec![mouse(outside, false)]));
}

/// A key cap that lights when its key is the thing to press and fills
/// while it is held.
fn cap(ui: &mut egui::Ui, label: &str, wanted: Option<egui::Color32>, held: bool) {
    let font = egui::FontId::proportional(13.);
    let galley = ui.painter().layout_no_wrap(label.into(), font, egui::Color32::WHITE);
    let size = egui::vec2((galley.size().x + 12.).max(24.), 22.);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter();
    let edge = wanted.unwrap_or(egui::Color32::from_gray(120));
    let fill = if held { edge.gamma_multiply(0.55) } else { egui::Color32::from_gray(34) };
    p.rect_filled(rect, 5., fill);
    p.rect_stroke(
        rect,
        5.,
        egui::Stroke::new(if wanted.is_some() { 2_f32 } else { 1_f32 }, edge),
        egui::StrokeKind::Inside,
    );
    p.galley(rect.center() - galley.size() / 2., galley, egui::Color32::WHITE);
}

/// What the keys do, lit by what the fight asks for just now.
fn legend(ui: &mut egui::Ui, cue: &Cue, mirror: bool, down: bool, pressed: f32) {
    let lean = if mirror { -cue.lean } else { cue.lean };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.;
        cap(ui, "Space", cue.reel().then_some(cue.color), down);
        ui.label("reel");
        ui.add_space(10.);
        cap(ui, "A", (lean < 0.).then_some(cue.color), pressed < 0.);
        cap(ui, "D", (lean > 0.).then_some(cue.color), pressed > 0.);
        ui.label("lean the rod");
    });
}

/// The water in front of the angler seen from above: kelp on one side,
/// the fish, and where the rod leans. Hold it to crank, slide along it to
/// lean. Returns whether the crank is down and the lean, in screen terms.
fn pad(ui: &mut egui::Ui, r: &Reel, mirror: bool) -> (bool, Option<f32>) {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(260., 72.), egui::Sense::click_and_drag());
    let down = response.is_pointer_button_down_on();
    let lean = (down || response.hovered())
        .then(|| ui.input(|i| i.pointer.latest_pos()))
        .flatten()
        .map(|p| ((p.x - rect.center().x) / (rect.width() * 0.4)).clamp(-1., 1.));
    let flip = if mirror { -1. } else { 1. };
    let x = |side: f32| rect.center().x + side * flip * rect.width() * 0.46;
    let p = ui.painter_at(rect);
    let sea = if down {
        egui::Color32::from_rgb(52, 92, 112)
    } else {
        egui::Color32::from_rgb(40, 66, 82)
    };
    p.rect_filled(rect, 6., sea);
    // The bank the fish has to reach.
    let shore = egui::Rect::from_min_max(
        egui::pos2(rect.left(), rect.bottom() - 9.),
        rect.right_bottom(),
    );
    p.rect_filled(shore, 0., egui::Color32::from_rgb(112, 100, 84));
    let kelp = r.kelp();
    if kelp != 0. {
        let (a, b) = (x(kelp * KELP), x(kelp));
        let bed = egui::Rect::from_x_y_ranges(a.min(b)..=a.max(b), rect.top()..=shore.top());
        let colour = if r.in_kelp() {
            BAD.linear_multiply(0.45 + 0.4 * r.fouling())
        } else {
            egui::Color32::from_rgb(78, 84, 38)
        };
        p.rect_filled(bed, 4., colour);
        p.text(
            bed.center_top() + egui::vec2(0., 2.),
            egui::Align2::CENTER_TOP,
            "kelp",
            egui::FontId::proportional(11.),
            egui::Color32::from_gray(210),
        );
    }
    // The rod, from the hand on the bank to where it points.
    let hand = egui::pos2(rect.center().x, rect.bottom() - 2.);
    let tip = egui::pos2(x(r.lean * 0.55), rect.bottom() - 20.);
    p.line_segment([hand, tip], egui::Stroke::new(3_f32, egui::Color32::from_rgb(196, 150, 96)));
    // The fish: far up the pad with the line out, at the bank when landed.
    let far = r.line.clamp(0., 1.);
    let at = egui::pos2(x(r.side), shore.top() - 8. - (shore.top() - rect.top() - 16.) * far);
    let string = if r.tension > 0.8 { BAD } else { egui::Color32::from_gray(230) };
    p.line_segment([tip, at], egui::Stroke::new(1.2_f32, string));
    // Nose toward where it is going: in to the bank when led, away on a run.
    let bolt = r.bolt();
    let nose = egui::vec2(r.heading() * flip * bolt, 1. - 1.7 * bolt);
    let nose = if nose.length() > 0.01 { nose.normalized() } else { egui::vec2(0., 1.) };
    let wide = egui::vec2(-nose.y, nose.x);
    let beat = (r.t * if r.running() { 26. } else { 9. }).sin() * if r.spent() { 0.3 } else { 1. };
    let colour = if r.spent() { egui::Color32::from_gray(170) } else { egui::Color32::WHITE };
    let stem = at - nose * 6.;
    let fork = stem - nose * 6. + wide * beat * 2.5;
    p.add(egui::Shape::convex_polygon(
        vec![at + nose * 9., at + wide * 4.2, stem, at - wide * 4.2],
        colour,
        egui::Stroke::NONE,
    ));
    p.add(egui::Shape::convex_polygon(
        vec![stem, fork + wide * 4., fork - wide * 4.],
        colour,
        egui::Stroke::NONE,
    ));
    if r.running() || r.turning() {
        // Spray where it breaks the surface.
        for k in 0..3 {
            let age = (r.t * 2.2 + k as f32 / 3.).fract();
            p.circle_stroke(
                at,
                5. + 10. * age,
                egui::Stroke::new(1_f32, egui::Color32::WHITE.linear_multiply(0.7 * (1. - age))),
            );
        }
    }
    p.text(
        rect.left_top() + egui::vec2(6., 3.),
        egui::Align2::LEFT_TOP,
        format!("{:.0} m out", far * 35.),
        egui::FontId::proportional(11.),
        egui::Color32::from_gray(210),
    );
    (down, lean)
}

fn play(
    ui: &mut egui::Ui,
    feed: &Feed,
    i: usize,
    g: &Angling,
    fish: Fish,
    kept: &mut Option<Game>,
    mirror: bool,
) -> Cue {
    let dt = ui.input(|input| input.stable_dt).min(0.1);
    let fresh = |stage, set| Game {
        who: i,
        seed: fish.seed,
        stage,
        sent: None,
        set,
        verdict: None,
        backswing: 0.,
    };
    let kelp = kelp_side(g.stand);
    let hooked = |set| Stage::Reel(Reel {
        side: cast_side(g),
        ..Reel::new(&fish, kelp, set)
    });
    let mut game = match kept.take() {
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
        _ if g.phase == Phase::Bite => fresh(Stage::Strike(Strike::new(&fish)), 0.5),
        // The strike just made carries into the fight.
        Some(game) if game.who == i && game.seed == fish.seed => {
            fresh(hooked(game.set), game.set)
        }
        _ => fresh(hooked(0.5), 0.5),
    };
    let keys = !ui.ctx().wants_keyboard_input();
    let (result, cue) = match &mut game.stage {
        Stage::Strike(s) => {
            let mut outcome = s.step(dt);
            let cue = if s.under() {
                Cue::plain("Strike!", GOOD)
            } else if s.dip() > 0. {
                Cue::plain("Nibble…", WARN)
            } else {
                Cue::plain("Wait…", egui::Color32::WHITE)
            };
            let strike = rod_button(
                ui,
                if s.under() {
                    "Strike now!   [Space]"
                } else {
                    "Strike   [Space]"
                },
            );
            if strike.is_pointer_button_down_on()
                || strike.clicked()
                || keys && ui.input(|k| k.key_pressed(egui::Key::Space) || k.key_pressed(egui::Key::J))
            {
                game.set = s.set();
                outcome = Some(s.strike());
            }
            ui.label("Wait until the float goes right under, then strike.");
            (outcome, cue)
        }
        Stage::Reel(r) => {
            let (held, slide) = pad(ui, r, mirror);
            let any = |list: [egui::Key; 3]| {
                keys && ui.input(|k| list.into_iter().any(|key| k.key_down(key)))
            };
            use egui::Key::{A, ArrowLeft, ArrowRight, ArrowUp, D, H, J, K, Space};
            let down = held || any([Space, J, ArrowUp]);
            let pressed = f32::from(u8::from(any([D, ArrowRight, K])))
                - f32::from(u8::from(any([A, ArrowLeft, H])));
            // Keys win over a resting pointer; both speak in screen terms.
            let screen = if pressed != 0. { pressed } else { slide.unwrap_or(0.) };
            let wanted = if mirror { -screen } else { screen };
            // A rod swings over, it does not teleport.
            let lean = r.lean + (wanted - r.lean).clamp(-dt * 5., dt * 5.);
            let outcome = r.step(dt, down, lean);
            let cue = r.cue(down);
            let color = if r.tension > 0.8 {
                BAD
            } else if r.tension > 0.6 || r.tension < SLACK {
                WARN
            } else {
                GOOD
            };
            legend(ui, &cue, mirror, down, pressed);
            strain(ui, r.tension, color);
            bar(ui, "Fish", r.stamina, egui::Color32::from_rgb(214, 150, 220), &[SPENT]);
            if r.loosening() > 0.25 {
                bar(ui, "Hook", 1. - r.loosening(), WARN, &[]);
            } else if let Some((words, color)) = r.set_words() {
                ui.colored_label(color, words);
            } else {
                ui.label(fish.words());
            }
            game.verdict = match outcome {
                Some(Play::Landed) if r.clean() => Some((
                    format!("A clean fight: {:.0} seconds, never in the red or the weed.", r.t),
                    GOOD,
                )),
                Some(Play::Landed) => Some((format!("Brought in after {:.0} seconds.", r.t), GOOD)),
                Some(Play::Lost(Slip::Snapped)) if r.fouling() >= 1. => Some((
                    "It wound the line into the kelp. Lean the rod away to turn it sooner.".into(),
                    WARN,
                )),
                _ => game.verdict.take(),
            };
            (outcome, cue)
        }
    };
    if let Some(play) = result
        && game.sent.is_none()
        && feed.input.try_send(Cmd::Rod(RodCmd::Play(i, play))).is_ok()
    {
        game.sent = Some(play);
    }
    *kept = Some(game);
    ui.ctx().request_repaint();
    cue
}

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
pub fn section(
    ui: &mut egui::Ui,
    feed: &Feed,
    i: usize,
    view: &mut View,
    watch: &mut crate::observer::Watch,
) {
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
        if ui.button(format!("Give the rod back to {n}")).clicked() {
            let _ = feed.input.try_send(Cmd::Rod(RodCmd::Drop(i)));
        }
    } else {
        ui.label(watching(name, &g));
        ui.weak(water_words(&v.water));
        if g.phase != Phase::Pack {
            if ui.button(format!("Take {n}'s rod")).clicked() {
                crate::navigation::go(
                    view,
                    feed,
                    watch,
                    crate::navigation::Destination::Follow(i, None),
                    crate::navigation::Source::WatchActivity,
                );
                view.inspect = false;
                view.join = true;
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
        s.push_str(&format!(
            " Best: {}, on day {}.",
            best.words(),
            at / 1440 + 1
        ));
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
    Rod(usize),
    Line(usize),
    Float,
    Cap,
    Catch,
    Tail,
    Lantern,
    Kelp(usize),
    /// A drop of spray thrown up by a fish at the surface.
    Spray(usize),
    /// A ring spreading from where it broke the water.
    Ring(usize),
}

const DROPS: usize = 9;
const RINGS: usize = 3;

/// Where a fish is breaking the surface, and how hard, 0 to 1.
#[derive(Clone, Copy)]
struct Splash {
    at: Vec3,
    force: f32,
    clock: f32,
}

/// A cheap repeatable scatter for the spray.
fn scatter(a: f32, b: f32) -> f32 {
    ((a * 12.9898 + b * 78.233).sin() * 43758.547).fract().abs()
}

impl Splash {
    /// One drop: thrown up and out, falling back in about half a second.
    /// Each drop starts over from wherever the fish is now.
    fn drop(&self, i: usize, size: f32) -> Option<(Vec3, f32)> {
        let turn = self.clock * 1.9 + i as f32 / DROPS as f32;
        let (throw, age) = (turn.floor(), turn.fract());
        let pick = |k: f32| scatter(i as f32 + k, throw);
        // A quiet fish throws only a few.
        if pick(0.3) > self.force * 1.15 {
            return None;
        }
        let angle = pick(1.7) * std::f32::consts::TAU;
        let out = (0.35 + 0.75 * pick(2.9)) * (0.5 + 0.5 * self.force);
        let up = (1.9 + 1.6 * pick(4.1)) * (0.55 + 0.45 * self.force);
        let s = age * 0.52;
        let rise = up * s - 4.9 * s * s;
        (rise > -0.02).then(|| {
            (
                self.at + (Vec3::new(angle.cos(), 0., angle.sin()) * out * s + Vec3::Y * rise) * size,
                (0.028 + 0.03 * pick(5.3)) * (1. - 0.5 * age) * size,
            )
        })
    }

    /// One ring: its radius in metres and how much of it is left, 1 to 0.
    fn ring(&self, i: usize, size: f32) -> (f32, f32) {
        let age = (self.clock * 0.8 + i as f32 / RINGS as f32).fract();
        ((0.18 + (0.5 + 0.7 * self.force) * age) * size, (1. - age) * (0.35 + 0.65 * self.force))
    }
}

/// Floats of bull kelp marking the bed beside each stand.
const FRONDS: usize = 12;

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
        cull_mode: None,
        double_sided: true,
        perceptual_roughness: 0.25,
        metallic: 0.12,
        ..default()
    });
    let flame = materials.add(StandardMaterial {
        base_color: raw(0xffd9a0),
        emissive: LinearRgba::rgb(9., 5.5, 2.2),
        ..default()
    });
    let weed = materials.add(StandardMaterial {
        base_color: raw(0x5a5a22),
        perceptual_roughness: 0.35,
        ..default()
    });
    let foam = materials.add(StandardMaterial {
        base_color: raw(0xf4fbff),
        unlit: true,
        ..default()
    });
    // A thin flat hoop, lying on the water.
    let hoop = meshes.add(
        Mesh::from(Annulus::new(0.86, 1.))
            .rotated_by(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
    );
    let catches = Catches::new(&mut meshes);
    for stand in 0..STANDS {
        for (part, mesh, material) in [
            (Part::Cap, &ball, &gut),
            (Part::Float, &ball, &cork),
            (Part::Catch, catches.mesh(Kind::Cod, false), &scales),
            (Part::Tail, catches.mesh(Kind::Cod, true), &scales),
            (Part::Lantern, &ball, &flame),
        ].into_iter().chain((0..SECTIONS).flat_map(|i| {
            [(Part::Rod(i), &stick, &cane), (Part::Line(i), &stick, &gut)]
        })).chain((0..FRONDS).map(|i| (Part::Kelp(i), &ball, &weed)))
            .chain((0..DROPS).map(|i| (Part::Spray(i), &ball, &foam)))
            .chain((0..RINGS).map(|i| (Part::Ring(i), &hoop, &foam))) {
            let mut e = commands.spawn((
                Tackle { stand, part },
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::default(),
                Visibility::Hidden,
                NotShadowCaster,
            ));
            if let Part::Ring(_) = part {
                // Each ring fades on its own.
                e.insert(MeshMaterial3d(materials.add(StandardMaterial {
                    base_color: raw(0xf4fbff),
                    unlit: true,
                    alpha_mode: AlphaMode::Blend,
                    cull_mode: None,
                    double_sided: true,
                    ..default()
                })));
            }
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
    commands.insert_resource(catches);
}

fn span(a: Vec3, b: Vec3, radius: f32) -> Transform {
    let d = b - a;
    let length = d.length().max(1e-3);
    Transform {
        translation: (a + b) / 2.,
        rotation: Quat::from_rotation_arc(Vec3::Y, d / length),
        scale: Vec3::new(radius, length, radius),
    }
}

/// The keys that work the rod, taken out of the camera's and the clock's
/// hands while the player holds one.
pub(super) fn without_rod_keys(keys: &ButtonInput<KeyCode>) -> ButtonInput<KeyCode> {
    let mut filtered = keys.clone();
    for key in [
        KeyCode::KeyA,
        KeyCode::KeyD,
        KeyCode::ArrowLeft,
        KeyCode::ArrowRight,
        KeyCode::ArrowUp,
        KeyCode::Space,
    ] {
        filtered.reset(key);
    }
    filtered
}

/// Keep the lens on the stretch of water still in play. Use a fraction
/// of the original framing so manual wheel adjustments survive each run.
pub(super) fn framing(g: &Angling, game: Option<&Game>) -> f32 {
    if g.phase == Phase::Landed {
        return game.map_or(1., |game| game.backswing);
    }
    if g.phase == Phase::Reel
        && let Some(game) = game
        && g.fish.is_some_and(|f| f.seed == game.seed)
        && let Stage::Reel(r) = &game.stage
    {
        // Keep room for the lifted rod until the catch is in hand.
        return 0.08 + 0.92 * r.line.clamp(0., 1.);
    }
    1.
}

pub fn stand_point(feed: &Feed, g: &Angling) -> Vec3 {
    let at = world(g.spot.stand);
    at.with_y(terrain::surface(&feed.ground, at.x.into(), at.z.into()) as f32)
}

const SECTIONS: usize = 8;

// Integrate the angle along the blank so the bend neither stretches the
// rod nor moves the handle out of the angler's grip.
fn blank(hand: Vec3, flat: Vec3, lean: f32, load: f32, size: f32) -> [Vec3; SECTIONS + 1] {
    let axis = |angle: f32| flat * angle.cos() + Vec3::Y * angle.sin();
    let mut point = hand;
    std::array::from_fn(|i| {
        if i == 0 { return hand - axis(lean) * 0.35 * size; }
        let t = (i as f32 - 0.5) / (SECTIONS - 1) as f32;
        if i > 1 {
            point += axis(lean - load * 1.45 * t * t) * (ROD * size / (SECTIONS - 1) as f32);
        }
        point
    })
}

#[derive(Clone, Copy)]
struct Rig {
    rod: [Vec3; SECTIONS + 1],
    line: [Vec3; SECTIONS + 1],
    float: Vec3,
    lantern: Vec3,
    fish: Option<Quat>,
    /// Where each kelp float rides and which way its blade trails.
    kelp: [Option<(Vec3, Quat)>; FRONDS],
    splash: Option<Splash>,
}

fn tackle(
    feed: &Feed,
    g: &Angling,
    t: f32,
    now: f32,
    size: f32,
    game: Option<&Game>,
) -> Rig {
    let foot = stand_point(feed, g);
    let level = water::surface_height(feed.view.minute);
    let out = world(g.spot.float).with_y(level);
    let flat = (out - foot).with_y(0.).normalize_or_zero();
    let hand = foot + (Vec3::Y * 1.05 + flat * 0.32) * size;
    let side = flat.cross(Vec3::Y);
    let target = out + side * REACH * cast_side(g);
    let stage = game
        .filter(|game| g.held && g.fish.is_some_and(|f| f.seed == game.seed))
        .map(|game| &game.stage);
    let mut tension = 0.;
    let mut fish = None;
    let mut splash = None;
    let fight = stage.and_then(|stage| match stage {
        Stage::Reel(r) if g.phase == Phase::Reel => Some(r),
        _ => None,
    });
    // The rod swings across the body to put side strain on the fish.
    let aim = fight.map_or(flat, |r| (flat + side * r.lean * 0.6).normalize_or_zero());
    let lean = match g.phase {
        Phase::Bite if let Some(Stage::Strike(s)) = stage => 0.72 - s.dip() * 0.18,
        Phase::Reel if let Some(Stage::Reel(r)) = stage => {
            tension = r.tension;
            let nod = if r.turning() || r.running() {
                0.12
            } else {
                0.025
            };
            1.23 - tension * 0.29 + (r.t * 21.).sin() * nod
        }
        // Back over the shoulder, then forward.
        Phase::Cast => 2.2 - 1.5 * crate::style::fade(0.15, 0.6, t),
        Phase::Bite => 0.62 + (now * 9.).sin() * 0.05,
        Phase::Reel => {
            tension = 0.5 + (now * 6.).sin() * 0.25;
            1.23 - tension * 0.29
        }
        Phase::Landed => 1.35,
        Phase::Rig | Phase::Pack => 1.45,
        Phase::Wait | Phase::Lost => 0.7,
    };
    let rod = blank(hand, aim, lean, tension, size);
    let tip = rod[SECTIONS];
    let bob = (now * 2.1 + g.stand as f32).sin() * 0.03;
    let near = foot + flat * 2.4 * size;
    let float = match g.phase {
        Phase::Cast => {
            let fly = crate::style::fade(0.45, 1., t);
            tip.lerp(target, fly) + Vec3::Y * (fly * (1. - fly) * 9.)
        }
        Phase::Wait => target + Vec3::Y * bob,
        Phase::Bite if let Some(Stage::Strike(s)) = stage => {
            if s.dip() > 0. {
                // The take boils the water where the float went down.
                splash = Some(Splash { at: target, force: 0.2 + 0.5 * s.dip(), clock: s.t });
            }
            target + Vec3::Y * (0.11 + bob - s.dip() * 0.56)
        }
        Phase::Bite => {
            splash = Some(Splash { at: target, force: 0.45, clock: now });
            target - Vec3::Y * (0.1 + 0.08 * (now * 11.).sin().abs())
        }
        Phase::Reel => {
            let (line, clock, k) = match stage {
                Some(Stage::Reel(r)) => (r.line.clamp(0., 1.), r.t, r.progress()),
                _ => (1. - t, now, ((t - 0.23) / 0.38).clamp(0., 1.)),
            };
            let arc = 4. * k * (1. - k);
            let movement = g.fish.map_or(Move::Dive, |f| Move::of(f.kind));
            let (sweep, height) = match movement {
                Move::Leap => (0.35, 1.05),
                Move::Dart => (1.7, 0.18),
                Move::Dive => (0.15, -0.48),
            };
            // On a falling tide the bank can extend well beyond the rod.
            // Lift out of the shallows before hauling across the shingle.
            let at = near.with_y(level).lerp(out, line);
            let bed = terrain::surface(&feed.ground, at.x.into(), at.z.into()) as f32;
            let lift = crate::style::fade(0.78, 1., 1. - line)
                .max(crate::style::fade(-0.65, 0., bed - level));
            let sway = (clock * 2.8).sin() * (0.38 + sweep * arc);
            let pitch = if movement == Move::Leap {
                1.35 - (k * std:: f32::consts::TAU).sin() * 0.85
            } else {
                1.35
            };
            let tilt = pitch * (1. - lift);
            // Dragged, it faces the bank. Running, it turns out and along it.
            let bolt = fight.map_or(0., |r| r.bolt());
            let away = fight.map_or(flat, |r| flat * 0.55 + side * r.heading());
            let toward = (-flat + side * (clock * 2.8).cos() * sweep)
                .lerp(away, bolt)
                .normalize_or_zero();
            let direction = Vec3::Y * tilt.cos() + toward * tilt.sin();
            let across = toward.cross(Vec3::Y);
            fish = Some(Quat::from_mat3(&Mat3::from_cols(across, direction, across.cross(direction))));
            // In the player's hands the fish is where the fight has put it.
            let across = fight.map_or((sway + REACH * cast_side(g)) * line, |r| {
                r.side * REACH * crate::style::fade(0.02, 0.4, line) + sway * 0.25 * line
            });
            // A run yanks the fish along its heading in short hard tugs.
            let tug = toward * bolt * (clock * 17.).sin().max(0.) * 0.16 * size;
            let place = at + side * across * (1. - lift) + tug * (1. - lift);
            // How hard it is breaking the surface: thrashing on a run or in
            // the weed, rolling in the shallows, barely stirring when spent.
            let force = match fight {
                Some(r) if r.spent() => 0.22,
                Some(r) if r.in_kelp() => 0.85,
                Some(r) if r.running() => 1.,
                Some(r) => (0.3 + 0.5 * crate::style::fade(0.35, 0.1, r.line)).max(0.9 * bolt),
                None => 0.35 + 0.65 * arc,
            } * (1. - lift);
            if force > 0.02 {
                splash = Some(Splash { at: place.with_y(level + 0.02), force, clock });
            }
            place
                + Vec3::Y * (bob - 0.09 + height * arc * (1. - lift)
                    + lift * (near.y.max(bed) - level + 1.05 * size))
        }
        Phase::Landed => hand + flat * 0.52 * size,
        Phase::Lost | Phase::Rig | Phase::Pack => {
            hand + (flat * 0.25 - Vec3::Y * 0.35) * size
        }
    };
    if g.phase == Phase::Landed {
        fish = Some(Quat::from_rotation_y((now * 3.).sin() * 0.52));
    }
    let sag = match fight {
        Some(r) => (1. - r.tension / 0.25).max(0.) * 0.85,
        _ if g.phase == Phase::Wait => 0.32,
        _ => 0.,
    };
    let line = std::array::from_fn(|i| {
        let k = i as f32 / SECTIONS as f32;
        tip.lerp(float, k) - Vec3::Y * (4. * k * (1. - k) * sag)
    });
    // The bed runs out along one side of the cast, wherever it is wet.
    let bed = kelp_side(g.stand);
    let kelp = std::array::from_fn(|i| {
        let k = i as f32 / (FRONDS - 1) as f32;
        let wobble = (i as f32 * 2.4 + f32::from(g.stand)).sin();
        let at = near.with_y(level).lerp(out, 0.34 + 0.74 * k)
            + side * bed * (REACH * (1.02 + 0.1 * wobble) + 0.5 + 1.4 * (i % 2) as f32);
        let floor = terrain::surface(&feed.ground, at.x.into(), at.z.into()) as f32;
        let swell = (now * 1.3 + i as f32 * 1.7).sin();
        (floor < level - 0.25).then(|| {
            (
                at + Vec3::Y * (0.03 * swell - 0.03),
                Quat::from_rotation_y(wobble * 0.9 + swell * 0.12 + bed),
            )
        })
    });
    Rig {
        rod,
        line,
        float,
        fish,
        lantern: foot + (side * 0.7 + Vec3::Y * 0.22) * size,
        kelp,
        splash,
    }
}

pub fn update(
    feed: Res<Feed>,
    view: Res<View>,
    time: Res<Time>,
    catches: Res<Catches>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut parts: Query<(
        &Tackle,
        &mut Transform,
        &mut Visibility,
        &mut Mesh3d,
        &MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let f = &feed.view;
    let now = time.elapsed_secs();
    let size = crate::cast::ground_scale(1.24, view.span, false, view.follow);
    // Followed from across thirty metres of water a fish is a speck. Draw
    // it and its spray larger the wider the shot, true to size up close.
    let show = if view.follow { (view.span / 11.).clamp(1., 3.2) } else { 1. };
    let mut stands = [None; STANDS];
    for pose in &f.poses {
        if let Some(g) = &pose.angling
            && let Some(slot) = stands.get_mut(g.stand as usize)
        {
            let t = crate::progress(f, pose) as f32;
            *slot = Some((g, tackle(&feed, g, t, now, size, view.rod_game.as_ref())));
        }
    }
    for (piece, mut transform, mut visibility, mut mesh, material) in &mut parts {
        let Some((g, rig)) = stands[piece.stand] else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let Rig {
            rod,
            line,
            float,
            lantern,
            fish,
            kelp,
            splash,
        } = rig;
        let shown = match piece.part {
            Part::Rod(i) => {
                *transform = span(rod[i], rod[i + 1], size * (0.026 - i as f32 * 0.0025));
                true
            }
            Part::Cap => {
                *transform = Transform::from_translation(float + Vec3::Y * 0.105 * size)
                    .with_scale(Vec3::new(0.06, 0.081, 0.06) * size);
                fish.is_none()
            }
            Part::Line(i) => {
                *transform = span(line[i], line[i + 1], if g.held { 0.014 } else { 0.006 } * size);
                true
            }
            Part::Float => {
                *transform = Transform::from_translation(float)
                    .with_scale(Vec3::new(0.085, 0.16, 0.085) * size);
                fish.is_none()
            }
            Part::Catch | Part::Tail => {
                if let (Some(fish), Some(pose)) = (g.fish, fish) {
                    let tail = piece.part == Part::Tail;
                    let model = catches.mesh(fish.kind, tail);
                    if &mesh.0 != model { mesh.0 = model.clone(); }
                    let far = if g.phase == Phase::Reel { show } else { 1. };
                    let long = (0.24 + (fish.grams as f32 / 7000.).sqrt() * 0.55) * size * far;
                    let beat = now * 14.;
                    let body = pose * Quat::from_rotation_z(beat.sin() * 0.15);
                    let (at, rotation) = if tail {
                        (float - body * Vec3::Y * long * catch::HINGE,
                         body * Quat::from_rotation_z(beat.cos() * 0.63))
                    } else { (float, body) };
                    *transform = Transform::from_translation(at).with_rotation(rotation).with_scale(Vec3::splat(long));
                    true
                } else { false }
            }
            Part::Kelp(i) => {
                if let Some((at, turn)) = kelp[i] {
                    // A bulb with its blades trailing flat on the surface.
                    *transform = Transform::from_translation(at)
                        .with_rotation(turn)
                        .with_scale(Vec3::new(0.34, 0.07, 1.25));
                }
                kelp[i].is_some()
            }
            Part::Spray(i) => match splash.and_then(|s| s.drop(i, size * show)) {
                Some((at, radius)) => {
                    *transform = Transform::from_translation(at).with_scale(Vec3::splat(radius));
                    true
                }
                None => false,
            },
            Part::Ring(i) => match splash {
                Some(s) => {
                    let (radius, left) = s.ring(i, size * show);
                    *transform = Transform::from_translation(s.at + Vec3::Y * 0.01 * i as f32)
                        .with_scale(Vec3::new(radius, 1., radius));
                    if let Some(m) = materials.get_mut(&material.0) {
                        m.base_color.set_alpha(left * 0.8);
                    }
                    true
                }
                None => false,
            },
            Part::Lantern => {
                *transform = Transform::from_translation(lantern)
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

    fn fish(fight: u8, seed: u64) -> Fish {
        Fish {
            kind: Kind::Cod,
            grams: 2000,
            fight,
            seed,
        }
    }

    #[test]
    fn a_loaded_rod_bends_without_moving_the_hand_or_stretching() {
        let hand = Vec3::Y;
        let straight = blank(hand, Vec3::X, 1., 0., 1.);
        let bent = blank(hand, Vec3::X, 1., 1., 1.);
        assert_eq!(bent[1], hand);
        assert_eq!(straight[0], bent[0]);
        assert!(bent[SECTIONS].y < straight[SECTIONS].y - 0.5);
        let length: f32 = bent[1..].windows(2).map(|p| p[0].distance(p[1])).sum();
        assert!((length - ROD).abs() < 0.0001);
    }

    #[test]
    fn a_cod_takes_line_then_tires() {
        let mut r = Reel::new(&fish(80, 77), 1., 0.5);
        let mut losses = vec![];
        for _ in 0..3 {
            r.t = r.start;
            r.line = 0.5;
            r.tension = 0.6;
            // Open water: this is about line, not the weed.
            r.side = -0.9 * r.kelp;
            while r.running() {
                assert_eq!(r.step(1. / 60., false, 0.), None);
            }
            losses.push(r.line - 0.5);
            assert!(r.recovering());
            let before = r.line;
            for _ in 0..60 {
                assert_eq!(r.step(1. / 60., true, 0.), None);
            }
            assert!(before - r.line > 0.23);
        }
        assert!(losses[0] > 0.25 && losses[0] > losses[1] && losses[1] > losses[2]);
    }

    #[test]
    fn shore_buttons_miss_recast_and_release() {
        shore_recast(0, 0);
        shore_recast(65, 65);
    }

    fn shore_recast(hold_frames: usize, expected: i8) {
        use egui::{Event, PointerButton, Pos2, Shape};
        use std::time::{Duration, Instant};
        let mut sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let who = loop {
            let minute = sim.state().clock.now;
            assert!(minute < 8 * 1440);
            sim.advance(minute + 1);
            if let Some(&i) = sim.anglers().first()
                && sim.get(i).angling.is_some_and(|g| {
                    g.phase == Phase::Wait && g.casts == 1 && g.until > minute + 45
                })
            {
                break i;
            }
        };
        let minute = sim.state().clock.now;
        let mut feed = Feed::from_sim(42, sim, minute);
        feed.input.send(Cmd::Select(who)).unwrap();
        feed.input.send(Cmd::Rod(RodCmd::Take(who))).unwrap();
        feed.input.send(Cmd::Rod(RodCmd::Skip)).unwrap();
        let ctx = egui::Context::default();
        let mut view = View::default();
        let mut render = |feed: &Feed, events| {
            ctx.run(
                egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        Pos2::ZERO,
                        egui::vec2(1024., 768.),
                    )),
                    ..default()
                },
                |ctx| bank(ctx, &mut view, feed, |_| Some(egui::pos2(512., 370.))),
            )
            .shapes
        };
        for (phase, cast, label) in [
            (Phase::Bite, 1, "Strike   [Space]"),
            (Phase::Lost, 1, "Scrap"),
            (Phase::Bite, 2, "Give back"),
        ] {
            let start = Instant::now();
            loop {
                feed.refresh();
                if feed.view.poses[who]
                    .angling
                    .is_some_and(|g| g.held && g.phase == phase && g.casts == cast)
                {
                    break;
                }
                assert!(
                    start.elapsed() < Duration::from_secs(5),
                    "waiting for {label}"
                );
                std::thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(feed.view.speed, 0);
            if cast == 2 {
                assert_eq!(feed.view.poses[who].angling.unwrap().aim, expected);
            }
            render(&feed, vec![]);
            let pos = render(&feed, vec![])
                .into_iter()
                .find_map(|s| match s.shape {
                    Shape::Text(t) if t.galley.text().starts_with(label) => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label}"));
            for pressed in [true, false] {
                if !pressed && label == "Scrap" {
                    for _ in 0..hold_frames {
                        render(&feed, vec![]);
                    }
                }
                render(
                    &feed,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            pressed,
                            button: PointerButton::Primary,
                            modifiers: default(),
                        },
                    ],
                );
            }
        }
        for _ in 0..400 {
            feed.refresh();
            if feed.view.fishing.hand.is_none() {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("rod still held");
    }

    /// Prints a minute and place with a fish on the line, for a still.
    #[test]
    #[ignore]
    fn where_they_fish() {
        let mut sim = sim_core::Sim::new(42, sim_core::EVERYONE);
        for minute in 1..8 * 1440 {
            sim.advance(minute);
            if let Some(&i) = sim.anglers().first()
                && let Some(g) = sim.get(i).angling
                && g.phase == Phase::Reel
                && (9 * 60..17 * 60).contains(&(minute % 1440))
            {
                println!("minute {minute} stand {} at {:?} float {:?}", g.stand, g.spot.stand, g.spot.float);
                return;
            }
        }
    }

    #[test]
    fn a_running_fish_throws_more_spray_than_a_spent_one() {
        let count = |force: f32| {
            (0..200)
                .map(|frame| {
                    let s = Splash { at: Vec3::new(3., -1., 7.), force, clock: frame as f32 / 60. };
                    (0..DROPS)
                        .filter_map(|i| s.drop(i, 1.))
                        .inspect(|(at, radius)| {
                            // Spray stays over the fish, above the water.
                            assert!(at.y > -1.05 && at.y < 0.2, "{at}");
                            assert!(at.with_y(-1.).distance(s.at) < 0.8, "{at}");
                            assert!(*radius > 0.01 && *radius < 0.07);
                        })
                        .count()
                })
                .sum::<usize>()
        };
        let (quiet, wild) = (count(0.22), count(1.));
        assert!(quiet > 0 && wild > quiet * 3, "{quiet} {wild}");
        let s = Splash { at: Vec3::ZERO, force: 1., clock: 0.1 };
        for i in 0..RINGS {
            let (radius, left) = s.ring(i, 1.);
            assert!((0.18..1.4).contains(&radius) && (0.0..=1.).contains(&left));
        }
    }

    #[test]
    fn the_rod_keys_are_kept_from_the_camera() {
        let mut keys = ButtonInput::<KeyCode>::default();
        for key in [KeyCode::KeyA, KeyCode::ArrowRight, KeyCode::Space, KeyCode::KeyQ] {
            keys.press(key);
        }
        let left = without_rod_keys(&keys);
        assert!(!left.pressed(KeyCode::KeyA) && !left.pressed(KeyCode::Space));
        // The right arrow would otherwise step the island's clock.
        assert!(!left.just_pressed(KeyCode::ArrowRight));
        assert!(left.pressed(KeyCode::KeyQ));
    }

    #[test]
    fn the_fight_panel_names_its_keys() {
        let ctx = egui::Context::default();
        let reel = Reel::new(&fish(50, 1), 1., 0.5);
        let cue = reel.cue(false);
        let out = ctx.run(default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                legend(ui, &cue, false, false, 0.);
                strain(ui, reel.tension, GOOD);
            });
        });
        let words: Vec<String> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.text().to_string()),
                _ => None,
            })
            .collect();
        for word in ["Space", "A", "D", "reel", "lean the rod", "slack", "snaps"] {
            assert!(words.iter().any(|w| w == word), "missing {word} in {words:?}");
        }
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

    #[test]
    fn holding_through_a_jump_gains_line_but_a_dive_can_snap_it() {
        for kind in [Kind::Char, Kind::Cod] {
            let mut r = Reel::new(&Fish { kind, ..fish(85, 42) }, 1., 0.5);
            r.t = r.start;
            r.tension = 0.55;
            let end = (0..36).find_map(|_| r.step(1. / 60., true, 0.));
            if kind == Kind::Char {
                assert_eq!(end, None);
                assert!(r.line < 0.86 && r.tension < 0.6);
            } else {
                assert_eq!(end, Some(Play::Lost(Slip::Snapped)));
            }
        }
    }

    /// Plays by the cue alone, a quarter of a second behind it.
    fn by_cue(fish: &Fish, steer: bool) -> (Play, Reel) {
        let mut r = Reel::new(fish, 1., 0.5);
        let mut delay = [(false, 0.); 15];
        let mut lean = 0_f32;
        for frame in 0..60 * 120 {
            let (down, want) = delay[frame % 15];
            let cue = r.cue(down);
            delay[frame % 15] = (cue.reel(), if steer { cue.lean } else { 0. });
            lean += (want - lean).clamp(-5. / 60., 5. / 60.);
            if let Some(end) = r.step(1. / 60., down, lean) {
                return (end, r);
            }
        }
        panic!("{fish:?} took over two minutes: {r:?}");
    }

    const KINDS: [Kind; 6] = [
        Kind::Cod,
        Kind::Greenling,
        Kind::Char,
        Kind::Rockfish,
        Kind::Flounder,
        Kind::Sculpin,
    ];

    #[test]
    fn following_the_cues_with_a_quarter_second_delay_lands_each_kind() {
        for kind in KINDS {
            for seed in 0..100 {
                let f = Fish { kind, ..fish((seed % 91) as u8 + 5, seed * 7919) };
                let (end, r) = by_cue(&f, true);
                assert_eq!(end, Play::Landed, "{kind:?} seed {seed}, {r:?}");
                assert!(r.t < 75., "{kind:?} seed {seed} took {} s", r.t);
            }
        }
    }

    #[test]
    fn a_rod_that_never_leans_loses_big_cod_to_the_kelp() {
        let (mut lost, mut slow, mut quick) = (0, 0., 0.);
        for seed in 0..100u64 {
            let f = fish((seed % 30) as u8 + 65, seed * 7919);
            let (end, r) = by_cue(&f, false);
            if end != Play::Landed {
                assert!(r.fouling() >= 1., "seed {seed} lost outside the kelp: {r:?}");
                lost += 1;
            }
            slow += r.t;
            let (end, r) = by_cue(&f, true);
            assert_eq!(end, Play::Landed);
            assert!(r.fouling() == 0., "seed {seed} reached the kelp while steered");
            quick += r.t;
        }
        println!("unsteered: {lost} lost, {slow:.0} s; steered {quick:.0} s");
        assert!(lost >= 25, "{lost} of 100 lost without steering");
        // Pan fish still come in for a hand that only cranks.
        let mut small = 0;
        for kind in KINDS {
            for seed in 0..50u64 {
                let f = Fish { kind, ..fish((seed % 30) as u8 + 5, seed * 104729) };
                small += usize::from(by_cue(&f, false).0 == Play::Landed);
            }
        }
        println!("small fish landed without steering: {small} of 300");
        assert!(small >= 255, "{small} of 300");
    }

    #[test]
    fn turning_a_run_tires_the_fish_and_keeps_it_from_the_weed() {
        let run = |lean: f32| {
            let mut r = Reel::new(&fish(80, 77), 1., 0.5);
            r.t = r.start;
            r.tension = 0.6;
            r.heading = 1.;
            let line = r.line;
            while r.running() && r.runs == 0 {
                assert_eq!(r.step(1. / 60., false, lean), None);
            }
            (r.side, 1. - r.stamina, r.line - line, r.tension)
        };
        let (free, free_work, ..) = run(0.);
        let (held, held_work, _, strain) = run(-1.);
        let (helped, ..) = run(1.);
        assert!(free > 0.35 && free < 0.8 && held < free * 0.45 && helped > free, "{free} {held} {helped}");
        assert!(held_work > free_work * 2., "{held_work} {free_work}");
        // Side strain keeps the line tight without the crank.
        assert!(strain > 0.4 && strain < 0.8, "{strain}");
    }

    #[test]
    fn a_tight_line_leads_a_resting_fish_out_of_the_kelp() {
        let mut r = Reel::new(&fish(60, 5), 1., 0.5);
        r.side = 0.95;
        r.tension = 0.4;
        assert!(r.in_kelp());
        assert!(r.cue(false).lean < 0.);
        // Cranking in the weed gains nothing.
        let line = r.line;
        r.step(1. / 60., true, 0.);
        assert!(r.line >= line);
        let mut frames = 0;
        while r.in_kelp() {
            assert_eq!(r.step(1. / 60., frames % 3 == 0, -1.), None, "{r:?}");
            frames += 1;
        }
        assert!(frames < 90, "{frames} frames to lead it out");
        assert!(!r.clean());
    }

    #[test]
    fn a_quick_strike_sets_the_hook_deeper() {
        let f = fish(50, 9);
        let mut s = Strike::new(&f);
        while !s.under() {
            s.step(1. / 60.);
        }
        let quick = s.set();
        while s.set() > 0.1 {
            s.step(1. / 60.);
        }
        assert!(quick > 0.9 && s.under() && s.strike() == Play::Hooked);
        let firm = Reel::new(&f, 1., quick);
        let light = Reel::new(&f, 1., s.set());
        assert!(firm.grace() > light.grace() * 1.5);
        assert!(firm.set_words().is_some_and(|w| w.0.contains("solid")));
        assert!(light.set_words().is_some_and(|w| w.0.contains("lightly")));
    }

    #[test]
    fn a_spent_fish_stops_running() {
        let mut r = Reel::new(&fish(70, 3), 1., 0.5);
        r.stamina = 0.05;
        r.t = r.end;
        r.tension = 0.4;
        r.step(1. / 60., true, 0.);
        assert!(r.spent() && !r.running() && !r.turning());
        assert!(r.cue(true).text.starts_with("Spent"));
        for _ in 0..60 * 5 {
            if r.step(1. / 60., r.tension < 0.6, 0.) == Some(Play::Landed) {
                return;
            }
        }
        panic!("a spent fish should come in within five seconds: {r:?}");
    }

    #[test]
    fn the_pad_cranks_on_a_hold_and_leans_with_a_slide() {
        use egui::{Event, PointerButton, pos2};
        let ctx = egui::Context::default();
        let reel = Reel::new(&fish(50, 1), 1., 0.5);
        let frame = |time, events| {
            let mut out = (false, None);
            let _ = ctx.run(egui::RawInput { time: Some(time), events, ..default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    out = pad(ui, &reel, false);
                });
            });
            out
        };
        let mouse = |pos, pressed| Event::PointerButton {
            pos, button: PointerButton::Primary, pressed, modifiers: default(),
        };
        let centre = pos2(138., 31.);
        assert_eq!(frame(0., vec![Event::PointerMoved(centre)]).0, false);
        assert!(frame(0.1, vec![mouse(centre, true)]).0);
        // Sliding well off the pad keeps the crank and pins the lean.
        let (down, lean) = frame(0.5, vec![Event::PointerMoved(pos2(400., 90.))]);
        assert!(down && lean == Some(1.));
        let (down, lean) = frame(0.7, vec![Event::PointerMoved(pos2(60., 31.))]);
        assert!(down && lean.is_some_and(|l| l < -0.5));
        assert!(!frame(0.9, vec![mouse(pos2(60., 31.), false)]).0);
    }

    #[test]
    fn a_heavy_hand_parts_the_line_and_an_idle_one_loses_the_hook() {
        let (mut snapped, mut slack) = (0, 0);
        for seed in 0..100u64 {
            let f = fish((seed % 60) as u8 + 35, seed * 104729);
            let mut r = Reel::new(&f, 1., 0.5);
            let end = loop {
                if let Some(end) = r.step(1. / 60., true, 0.) {
                    break end;
                }
            };
            snapped += usize::from(end == Play::Lost(Slip::Snapped));
            let mut r = Reel::new(&f, 1., 0.5);
            let end = loop {
                if let Some(end) = r.step(1. / 60., false, 0.) {
                    break end;
                }
            };
            slack += usize::from(end == Play::Lost(Slip::Slack));
        }
        assert!(snapped >= 90, "{snapped} of 100 snapped");
        assert_eq!(slack, 100);
    }

    #[test]
    fn small_fish_forgive() {
        let mut landed = 0;
        for seed in 0..100u64 {
            let mut r = Reel::new(&fish(8, seed * 31), 1., 0.5);
            let end = loop {
                if let Some(end) = r.step(1. / 60., true, 0.) {
                    break end;
                }
            };
            landed += usize::from(end == Play::Landed);
        }
        assert!(landed >= 60, "{landed} of 100");
    }
}
