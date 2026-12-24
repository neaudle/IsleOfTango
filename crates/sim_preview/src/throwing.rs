//! The target range as the observer sees and plays it
//! (`sim_core::target_range`).
//!
//! [`Aim`] is the game the observer plays with a resident's throws in hand:
//! pure state stepped by real seconds, so it can be tested without a
//! window. The hand is never quite still: a ring wanders over the board,
//! wider for an unpractised arm and on a windy day, and a throw lands where
//! the ring is at that instant. [`section`] is the card on the resident's
//! panel. [`build`] and [`update`] show where the latest three throws
//! landed on the middle board in the world.

use bevy::prelude::*;
use bevy_egui::egui;
use sim_core::target_range::{BOARD, BULL, Mark, RED, RangeVisit, THROWS, ring, ring_word, turn_words};

use crate::{
    Feed,
    bridge::{Cmd, RangeCmd},
};

fn roll(seed: &mut u64) -> f32 {
    *seed = seed.wrapping_add(0x9e3779b97f4a7c15);
    let mut x = *seed;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    ((x ^ (x >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// Seconds the arm can be held up before the throw goes anyway.
pub const HOLD: f32 = 9.;
/// Seconds a thrown one takes to reach the board.
const FLIGHT: f32 = 0.35;

/// One turn of three throws in the observer's hand.
#[derive(Clone, Debug)]
pub struct Aim {
    pub t: f32,
    /// When the arm came up for the throw now being aimed.
    since: f32,
    /// How far the ring wanders, in centimetres.
    reach: f32,
    /// How far a throw can land from the ring, in centimetres.
    scatter: f32,
    phase: [f32; 4],
    seed: u64,
    pub thrown: Vec<Mark>,
    /// The one in the air: when it lands.
    landing: Option<f32>,
}

impl Aim {
    /// `spread` is how widely the resident's own throws scatter today
    /// (`Sim::range_spread`): a better arm wanders less in any hand.
    pub fn new(spread: f32, seed: u64) -> Self {
        let mut seed = seed ^ 0x7a26;
        let phase = std::array::from_fn(|_| roll(&mut seed) * std::f32::consts::TAU);
        Aim {
            t: 0.,
            since: 0.,
            reach: spread * 1.5,
            scatter: spread * 0.2,
            phase,
            seed,
            thrown: vec![],
            landing: None,
        }
    }

    /// Where the ring is, in centimetres right of and above the bull.
    pub fn ring_at(&self) -> (f32, f32) {
        let (t, p) = (self.t, self.phase);
        // The arm tires: the longer it is held up, the wider it wanders.
        let tired = 1. + ((t - self.since) / HOLD).clamp(0., 1.) * 0.5;
        let r = self.reach * tired;
        (
            r * (0.64 * (1.7 * t + p[0]).sin() + 0.36 * (3.9 * t + p[1]).sin()),
            r * 0.85 * (0.64 * (2.3 * t + p[2]).sin() + 0.36 * (4.7 * t + p[3]).sin()),
        )
    }

    pub fn done(&self) -> bool {
        self.thrown.len() >= THROWS && self.landing.is_none()
    }

    /// One is in the air.
    pub fn flying(&self) -> bool {
        self.landing.is_some()
    }

    /// How much longer the arm can be held up, 1 down to 0.
    pub fn held(&self) -> f32 {
        1. - ((self.t - self.since) / HOLD).clamp(0., 1.)
    }

    /// Let go now. The throw lands close to where the ring is.
    pub fn throw(&mut self) {
        if self.thrown.len() >= THROWS || self.landing.is_some() {
            return;
        }
        let (x, y) = self.ring_at();
        let mut off = || (roll(&mut self.seed) + roll(&mut self.seed) - 1.) * self.scatter;
        let at = |v: f32| v.clamp(-127., 127.) as i8;
        let mark = (at(x + off()), at(y + off()));
        self.thrown.push(mark);
        self.landing = Some(self.t + FLIGHT);
    }

    /// Advance by real seconds. An arm held up too long throws anyway.
    pub fn step(&mut self, dt: f32) {
        self.t += dt;
        if let Some(at) = self.landing {
            if self.t >= at {
                self.landing = None;
                self.since = self.t;
            }
        } else if self.thrown.len() < THROWS && self.t - self.since >= HOLD {
            self.throw();
        }
    }

    pub fn marks(&self) -> Option<[Mark; THROWS]> {
        self.done().then(|| [self.thrown[0], self.thrown[1], self.thrown[2]])
    }
}

/// The turn in progress, kept between frames in egui's memory.
#[derive(Clone, Debug)]
struct Game {
    who: usize,
    turn: usize,
    aim: Aim,
    /// Real seconds the finished turn has been shown.
    shown: f32,
    sent: bool,
}

const WOOD: egui::Color32 = egui::Color32::from_rgb(74, 48, 33);
const CREAM: egui::Color32 = egui::Color32::from_rgb(245, 227, 184);
const REDC: egui::Color32 = egui::Color32::from_rgb(184, 41, 36);
const GOOD: egui::Color32 = egui::Color32::from_rgb(120, 210, 150);
const WARN: egui::Color32 = egui::Color32::from_rgb(255, 208, 114);

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// Draws the board with the throws that have landed on it, and the ring
/// when there is one. Returns whether the board was clicked.
fn board(
    ui: &mut egui::Ui,
    marks: &[Mark],
    ring_at: Option<(f32, f32)>,
    size: f32,
    click: bool,
) -> bool {
    // The picture shows a little past the board's edge, where wide ones go.
    let (half_w, half_h) = (110., 96.);
    let k = size / (2. * half_w);
    let sense = if click { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size, 2. * half_h * k), sense);
    let p = ui.painter_at(rect);
    let c = rect.center();
    let at = |x: f32, y: f32| egui::pos2(c.x + x * k, c.y - y * k);
    let square = |hx: i32, hy: i32| {
        egui::Rect::from_center_size(c, egui::vec2(2. * hx as f32 * k, 2. * hy as f32 * k))
    };
    p.rect_filled(rect, 4., WOOD);
    p.rect_filled(square(BOARD.0, BOARD.1), 2., CREAM);
    p.rect_filled(square(RED, RED), 1., REDC);
    p.rect_filled(square(BULL, BULL), 1., CREAM);
    for (n, &(x, y)) in marks.iter().enumerate() {
        let x = f32::from(x).clamp(-half_w + 4., half_w - 4.);
        let y = f32::from(y).clamp(-half_h + 4., half_h - 4.);
        p.circle_filled(at(x, y), (4.5 * k).max(3.), egui::Color32::from_rgb(28, 40, 52));
        p.circle_stroke(
            at(x, y),
            (4.5 * k).max(3.),
            egui::Stroke::new(1_f32, egui::Color32::WHITE),
        );
        if size > 150. {
            p.text(
                at(x, y) + egui::vec2(7., -7.),
                egui::Align2::LEFT_BOTTOM,
                format!("{}", n + 1),
                egui::FontId::proportional(10.),
                egui::Color32::WHITE,
            );
        }
    }
    if let Some((x, y)) = ring_at {
        let x = x.clamp(-half_w, half_w);
        let y = y.clamp(-half_h, half_h);
        let on = ring((x.clamp(-127., 127.) as i8, y.clamp(-127., 127.) as i8));
        let colour = match on {
            3 => GOOD,
            2 => WARN,
            _ => egui::Color32::WHITE,
        };
        let stroke = egui::Stroke::new(2_f32, colour);
        p.circle_stroke(at(x, y), 9., stroke);
        p.line_segment([at(x, y) - egui::vec2(14., 0.), at(x, y) - egui::vec2(5., 0.)], stroke);
        p.line_segment([at(x, y) + egui::vec2(5., 0.), at(x, y) + egui::vec2(14., 0.)], stroke);
        p.line_segment([at(x, y) - egui::vec2(0., 14.), at(x, y) - egui::vec2(0., 5.)], stroke);
        p.line_segment([at(x, y) + egui::vec2(0., 5.), at(x, y) + egui::vec2(0., 14.)], stroke);
    }
    response.clicked()
}

/// The observer's turn: three throws in real time, then the island hears
/// where they landed.
fn play(ui: &mut egui::Ui, feed: &Feed, i: usize, g: &RangeVisit) {
    let id = egui::Id::new("range-game");
    let dt = ui.input(|input| input.stable_dt).min(0.1);
    let kept: Option<Game> = ui.data(|d| d.get_temp(id));
    let mut game = match kept {
        Some(game) if game.who == i && game.turn == g.turns => game,
        _ => Game {
            who: i,
            turn: g.turns,
            aim: Aim::new(
                feed.view.range.spread,
                (i as u64) << 20 ^ g.turns as u64 ^ feed.view.minute << 8,
            ),
            shown: 0.,
            sent: false,
        },
    };
    game.aim.step(dt);
    let aiming = !game.aim.done() && !game.aim.flying();
    let clicked = board(
        ui,
        &game.aim.thrown[..game.aim.thrown.len() - usize::from(game.aim.flying())],
        aiming.then(|| game.aim.ring_at()),
        260.,
        true,
    );
    let left = THROWS - game.aim.thrown.len();
    ui.label(if game.aim.done() {
        let marks = game.aim.marks().unwrap();
        let total: u8 = marks.iter().map(|&m| ring(m)).sum();
        egui::RichText::new(format!("{}: {total} this turn.", capital(&turn_words(marks))))
            .color(GOOD)
            .strong()
    } else if game.aim.flying() {
        egui::RichText::new("Away...")
    } else {
        egui::RichText::new(format!(
            "Click the target or press J when the ring crosses the centre. {} to shoot.",
            match left {
                3 => "Three arrows",
                2 => "Two arrows",
                _ => "One arrow",
            }
        ))
        .strong()
    });
    if aiming {
        let held = game.aim.held();
        let (bar, _) = ui.allocate_exact_size(egui::vec2(260., 6.), egui::Sense::hover());
        let p = ui.painter_at(bar);
        p.rect_filled(bar, 2., egui::Color32::from_gray(40));
        let mut fill = bar;
        fill.set_width(bar.width() * held);
        p.rect_filled(fill, 2., if held < 0.3 { WARN } else { GOOD });
        ui.weak("A drawn bow tires the arm: hold too long and the arrow goes by itself.");
    }
    let button = egui::Button::new(egui::RichText::new("Loose (J)").size(18.))
        .min_size(egui::vec2(160., 34.));
    let key = ui.input(|input| input.key_pressed(egui::Key::J));
    if (ui.add_enabled(aiming, button).clicked() || clicked || key) && aiming {
        game.aim.throw();
    }
    if let Some(marks) = game.aim.marks() {
        game.shown += dt;
        if game.shown > 0.9
            && !game.sent
            && feed.input.try_send(Cmd::Range(RangeCmd::Play(i, marks))).is_ok()
        {
            game.sent = true;
        }
    }
    ui.data_mut(|d| d.insert_temp(id, game));
    ui.ctx().request_repaint();
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// "steady", by how widely the throws scatter.
fn arm_words(spread: f32) -> &'static str {
    if spread < 24. {
        "a steady aim"
    } else if spread < 31. {
        "a fair aim"
    } else if spread < 38. {
        "an unpractised aim"
    } else {
        "a wild aim"
    }
}

fn log_line(n: &str, log: &sim_core::target_range::RangeLog) -> Option<String> {
    if log.games == 0 {
        return None;
    }
    let rounds = match log.games {
        1 => "one round".to_string(),
        k => format!("{k} rounds"),
    };
    let mut s = format!(
        "{n} has played {rounds} at the range and won {}. Best score: {} of 27.",
        log.wins, log.best
    );
    match log.cleared {
        0 => {}
        1 => s.push_str(" Once put all three in the bull."),
        k => s.push_str(&format!(" Put all three in the bull {k} times.")),
    }
    Some(s)
}

/// The target range card on a resident's panel.
pub fn section(ui: &mut egui::Ui, feed: &Feed, i: usize) {
    let (d, f) = (&feed.data, &feed.view);
    let v = &f.range;
    let n = first(d.people[i].name.as_str());
    let game = f
        .range_visit
        .filter(|g| g.result.is_none() && g.players.contains(&Some(i)));
    let Some(g) = game else {
        // Not at the targets: a line for those who have been.
        if let Some(line) = log_line(n, &v.log) {
            ui.strong("Target range");
            ui.weak(line);
            ui.separator();
        }
        return;
    };
    ui.strong("At the target range");
    let slot = usize::from(g.players[1] == Some(i));
    let other = g.players[1 - slot];
    let held = v.hand == Some(i);
    match other {
        None => {
            ui.label(format!("{n} has signed up and is waiting for someone to play."));
        }
        Some(o) => {
            let on = first(d.people[o].name.as_str());
            ui.label(format!(
                "{n} {} – {} {on}, {} of 6 turns shot.",
                g.scores[slot],
                g.scores[1 - slot],
                g.turns
            ));
        }
    }
    let waiting = held && v.waiting && v.turn == Some(i);
    if waiting {
        ui.colored_label(WARN, format!("You have {n}'s bow, and it is {n}'s turn."));
        play(ui, feed, i, &g);
    } else {
        if let Some((marks, by)) = g.marks {
            let whose = g.players[usize::from(by)].map_or("", |p| first(d.people[p].name.as_str()));
            ui.horizontal(|ui| {
                board(ui, &marks, None, 120., false);
                let total: u8 = marks.iter().map(|&m| ring(m)).sum();
                ui.label(format!(
                    "{whose}'s last three: {}. {total} for the turn.",
                    turn_words(marks)
                ));
            });
        }
        if held {
            ui.colored_label(WARN, format!("You have {n}'s bow."));
            match (other, v.turn) {
                (None, _) => {
                    ui.label("Nobody has come to play yet.");
                }
                (Some(_), Some(t)) if t != i => {
                    ui.label(format!(
                        "{} is shooting. The clock stops by itself when it is {n}'s turn.",
                        first(d.people[t].name.as_str())
                    ));
                }
                _ => {
                    ui.label(format!("{n} is stepping up to the line."));
                }
            }
            if v.skipping {
                ui.weak(format!("Running on to {n}'s turn..."));
            } else if ui.button(format!("Skip to {n}'s turn")).clicked() {
                let _ = feed.input.try_send(Cmd::Range(RangeCmd::Skip));
            }
        }
    }
    if held {
        if ui.button(format!("Give the bow back to {n}")).clicked() {
            let _ = feed.input.try_send(Cmd::Range(RangeCmd::Drop));
        }
    } else {
        if ui.button(format!("Take {n}'s bow")).clicked() {
            let _ = feed.input.try_send(Cmd::Range(RangeCmd::Take(i)));
        }
        ui.weak(format!(
            "You shoot three arrows each turn. The score and the practice are {n}'s."
        ));
    }
    ui.weak(format!(
        "{n} has {}{}. The bull scores 3, the red 2, the outer 1.",
        arm_words(v.spread),
        if v.wind_kmh >= 25 {
            format!(", and the wind is {} km/h across the range", v.wind_kmh)
        } else {
            String::new()
        }
    ));
    if let Some(line) = log_line(n, &v.log) {
        ui.weak(line);
    }
    if let Some((who, why)) = &v.note
        && *who == i
    {
        ui.colored_label(WARN, why);
    }
    ui.separator();
}

/// What the latest turn was, for the label over the range.
pub fn last_turn(names: [&str; 2], g: &RangeVisit) -> Option<String> {
    let (marks, by) = g.marks?;
    let who = first(names[usize::from(by).min(1)]);
    Some(match marks.map(ring) {
        [3, 3, 3] => format!("{who}: three in the bull!"),
        [0, 0, 0] => format!("{who}: all three wide"),
        rings => format!(
            "{who}: {}",
            rings.map(|r| ring_word(r).trim_start_matches("the ")).join(", ")
        ),
    })
}

/// One of the three throws stuck in the middle board.
#[derive(Component)]
pub struct Stuck(usize);

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    if !feed.data.rooms.iter().any(|r| r.key == sim_core::target_range::VENUE) {
        return;
    }
    let mesh = meshes.add(Sphere::new(0.06));
    let colours = [
        Color::srgb(0.13, 0.32, 0.55),
        Color::srgb(0.95, 0.72, 0.2),
        Color::srgb(0.16, 0.5, 0.3),
    ];
    for (n, colour) in colours.into_iter().enumerate() {
        commands.spawn((
            Stuck(n),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(materials.add(colour)),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
}

/// Where a throw that landed at `mark` sits in the world: on the face of
/// the middle board, or in the grass under the wall when it went wide.
pub fn stuck_at(range: Vec3, mark: Mark) -> Vec3 {
    let (x, y) = (f32::from(mark.0) / 100., f32::from(mark.1) / 100.);
    if ring(mark) == 0 {
        range + Vec3::new(x, 0.06, 5.2)
    } else {
        range + Vec3::new(x, 1.48 + y, 5.5)
    }
}

pub fn update(feed: Res<Feed>, mut stuck: Query<(&Stuck, &mut Transform, &mut Visibility)>) {
    let marks = feed.view.range_visit.and_then(|g| Some((g.room, g.marks?.0)));
    for (s, mut transform, mut visibility) in &mut stuck {
        match marks {
            Some((room, marks)) => {
                let range = crate::target_range::point(&feed.data, room);
                transform.translation = stuck_at(range, marks[s.0]);
                *visibility = Visibility::Visible;
            }
            None => *visibility = Visibility::Hidden,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays one turn: `go` decides each frame whether to let go.
    fn turn(spread: f32, seed: u64, go: impl Fn(&Aim) -> bool) -> u32 {
        let mut aim = Aim::new(spread, seed);
        let mut frames = 0;
        while !aim.done() {
            aim.step(1. / 60.);
            if !aim.flying() && !aim.done() && go(&aim) {
                aim.throw();
            }
            frames += 1;
            assert!(frames < 60 * 60, "a turn never ended");
        }
        aim.marks().unwrap().iter().map(|&m| u32::from(ring(m))).sum()
    }

    fn mean(spread: f32, go: impl Fn(&Aim) -> bool + Copy) -> f32 {
        (0..200).map(|seed| turn(spread, seed, go)).sum::<u32>() as f32 / 200.
    }

    /// A patient hand that lets go only over the bull scores far better
    /// than the resident's own arm would, which is the point of helping;
    /// a hand that throws at once does no better than the resident; and
    /// a hand that never throws still finishes the turn.
    #[test]
    fn patience_pays() {
        let near = |aim: &Aim| {
            let (x, y) = aim.ring_at();
            x.abs() < 9. && y.abs() < 9.
        };
        for spread in [22., 32., 44.] {
            let careful = mean(spread, near);
            let hasty = mean(spread, |_| true);
            let idle = mean(spread, |_| false);
            println!("spread {spread}: careful {careful:.1}, hasty {hasty:.1}, idle {idle:.1}");
            assert!(careful >= 6.5, "{careful}");
            assert!(careful > hasty + 1.5, "{careful} {hasty}");
            assert!(idle < careful);
        }
        // A steadier arm is easier in any hand.
        assert!(mean(22., |_| true) > mean(44., |_| true));
    }

    #[test]
    fn stuck_marks_sit_on_the_board_or_in_the_grass() {
        let range = Vec3::new(10., 0., 20.);
        assert_eq!(stuck_at(range, (0, 0)), Vec3::new(10., 1.48, 25.5));
        assert!(stuck_at(range, (120, 0)).y < 0.1);
    }

    #[test]
    fn label() {
        let names = ["Cam Day", "Bex Brant"];
        let mut g: RangeVisit = serde_json::from_value(serde_json::json!({
            "room": 0, "players": [0, 1], "spectator": null, "scores": [0, 0], "turns": 1,
            "deadline": 9, "result": null, "started": [0, 0], "spectator_start": 0, "event": 0
        }))
        .unwrap();
        assert_eq!(last_turn(names, &g), None);
        g.marks = Some(([(0, 0), (30, 0), (120, 0)], 1));
        assert_eq!(last_turn(names, &g).unwrap(), "Bex: bull, red, wide");
        g.marks = Some(([(0, 0); 3], 0));
        assert_eq!(last_turn(names, &g).unwrap(), "Cam: three in the bull!");
    }
}
