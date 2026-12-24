//! Standing over a pot as the observer sees and plays it
//! (`sim_core::stove`).
//!
//! Two small games, each pure state stepped by real seconds so it can be
//! tested without a window. [`Salt`] is the seasoning: the cellar pours
//! faster the longer it is tipped, so the last of it goes in by taps, and
//! what is in cannot be taken out. [`Heat`] is the minding: the flame is
//! turned up while the knob is held and sinks when it is let go, the pot
//! follows the flame late, and a draught through the kitchen pushes it
//! about. [`section`] is the card on the cook's panel.

use bevy_egui::egui;
use sim_core::stove::{CookLog, DISH, Fire, STEPS};

use crate::{
    Feed,
    bridge::{Cmd, StoveCmd},
};

fn roll(seed: &mut u64) -> f32 {
    *seed = seed.wrapping_add(0x9e3779b97f4a7c15);
    let mut x = *seed;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    ((x ^ (x >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// How much a cook's own skill (15 to 90) steadies the observer's hand,
/// 0 to 1.
fn ease(skill: u32) -> f32 {
    ((skill as f32 - 15.) / 75.).clamp(0., 1.)
}

/// Seconds before the pot comes to the boil and the seasoning is over.
pub const SALT_TIME: f32 = 12.;
/// More than this over the mark is far too much.
const OVER: f32 = 0.12;

/// The seasoning in the observer's hand.
#[derive(Clone, Debug)]
pub struct Salt {
    pub t: f32,
    /// How much is in, where `target` is what the dish wants.
    pub level: f32,
    pub target: f32,
    /// Seconds the cellar has been tipped without a break.
    tipped: f32,
    /// How unevenly the cellar pours.
    uneven: f32,
    /// How near the mark counts as exact.
    exact: f32,
    phase: f32,
    stopped: bool,
}

impl Salt {
    pub fn new(skill: u32, seed: u64) -> Self {
        let mut seed = seed ^ 0x5a17;
        let e = ease(skill);
        Salt {
            t: 0.,
            level: 0.,
            target: 0.5 + 0.3 * roll(&mut seed),
            tipped: 0.,
            uneven: 0.45 * (1. - e),
            exact: 0.025 + 0.02 * e,
            phase: roll(&mut seed) * std::f32::consts::TAU,
            stopped: false,
        }
    }

    pub fn done(&self) -> bool {
        self.stopped || self.t >= SALT_TIME
    }

    /// How much longer there is, 1 down to 0.
    pub fn left(&self) -> f32 {
        1. - (self.t / SALT_TIME).clamp(0., 1.)
    }

    /// Taste it and leave it there.
    pub fn stop(&mut self) {
        self.stopped = true;
    }

    /// Advance by real seconds, pouring while `held`.
    pub fn step(&mut self, dt: f32, held: bool) {
        if self.done() {
            return;
        }
        self.t += dt;
        if held {
            self.tipped += dt;
            let lumpy = 1. + self.uneven * (9. * self.t + self.phase).sin();
            let rate = (0.1 + 0.42 * self.tipped) * lumpy.max(0.2);
            self.level = (self.level + rate * dt).min(1.3);
        } else {
            self.tipped = 0.;
        }
    }

    /// How far over (positive) or under the mark it is.
    pub fn off(&self) -> f32 {
        self.level - self.target
    }

    /// 3 exact, 2 well seasoned, 1 by guesswork, 0 far too much.
    pub fn mark(&self) -> u8 {
        let off = self.off();
        if off > OVER {
            0
        } else if off.abs() <= self.exact {
            3
        } else if off.abs() <= 0.08 {
            2
        } else {
            1
        }
    }
}

/// Seconds the heat has to be minded.
pub const HEAT_TIME: f32 = 14.;
/// The heat the dish wants, low and high.
pub const BAND: (f32, f32) = (0.5, 0.68);
/// Above this the bottom is burning.
pub const SCORCH: f32 = 0.86;
/// Seconds of burning before it is caught.
pub const BURN: f32 = 1.6;

/// The minding of the heat in the observer's hand.
#[derive(Clone, Debug)]
pub struct Heat {
    pub t: f32,
    /// How high the flame is turned, 0 to 1.
    pub flame: f32,
    /// How hot the pot is, 0 to 1. It follows the flame late.
    pub temp: f32,
    /// Seconds spent at the right heat.
    pub held: f32,
    /// Seconds spent burning.
    pub scorch: f32,
    /// How hard the draught pushes the pot about.
    draught: f32,
    phase: [f32; 2],
}

impl Heat {
    pub fn new(skill: u32, seed: u64) -> Self {
        let mut seed = seed ^ 0xf1a3;
        Heat {
            t: 0.,
            flame: 0.45,
            temp: 0.42,
            held: 0.,
            scorch: 0.,
            draught: 0.06 + 0.14 * (1. - ease(skill)),
            phase: std::array::from_fn(|_| roll(&mut seed) * std::f32::consts::TAU),
        }
    }

    pub fn done(&self) -> bool {
        self.t >= HEAT_TIME || self.scorch >= BURN
    }

    pub fn left(&self) -> f32 {
        1. - (self.t / HEAT_TIME).clamp(0., 1.)
    }

    pub fn in_band(&self) -> bool {
        (BAND.0..=BAND.1).contains(&self.temp)
    }

    pub fn burning(&self) -> bool {
        self.temp > SCORCH
    }

    /// Advance by real seconds, turning the flame up while `held`.
    pub fn step(&mut self, dt: f32, held: bool) {
        if self.done() {
            return;
        }
        self.t += dt;
        self.flame = (self.flame + if held { 0.6 } else { -0.5 } * dt).clamp(0., 1.);
        let t = self.t;
        let draught = self.draught
            * (0.6 * (1.1 * t + self.phase[0]).sin() + 0.4 * (2.7 * t + self.phase[1]).sin());
        self.temp += (self.flame + draught - self.temp) * 1.5 * dt;
        self.temp = self.temp.clamp(0., 1.);
        if self.in_band() {
            self.held += dt;
        }
        if self.burning() {
            self.scorch += dt;
        }
    }

    /// The share of the time spent at the right heat, 0 to 1.
    pub fn share(&self) -> f32 {
        self.held / HEAT_TIME
    }

    /// 3 never lost hold of, 2 held well, 1 never properly held, 0 caught.
    pub fn mark(&self) -> u8 {
        if self.scorch >= BURN {
            0
        } else if self.share() >= 0.68 {
            3
        } else if self.share() >= 0.38 {
            2
        } else {
            1
        }
    }
}

#[derive(Clone, Debug)]
enum Stage {
    Salt(Salt),
    Heat(Heat),
}

/// The step in progress, kept between frames in egui's memory.
#[derive(Clone, Debug)]
struct Game {
    who: usize,
    serial: u32,
    step: usize,
    stage: Stage,
    /// Real seconds the finished step has been shown.
    shown: f32,
    sent: bool,
}

const GOOD: egui::Color32 = egui::Color32::from_rgb(120, 210, 150);
const WARN: egui::Color32 = egui::Color32::from_rgb(255, 208, 114);
const BAD: egui::Color32 = egui::Color32::from_rgb(235, 110, 95);
const IRON: egui::Color32 = egui::Color32::from_rgb(38, 40, 46);
const WIDTH: f32 = 260.;

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn clock(at: u64) -> String {
    format!("{:02}:{:02}", at % 1440 / 60, at % 60)
}

/// A strip that fills from the left, with a marked stretch that is wanted.
fn strip(ui: &mut egui::Ui, fill: f32, colour: egui::Color32, want: (f32, f32), danger: Option<f32>) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(WIDTH, 22.), egui::Sense::hover());
    let p = ui.painter_at(rect);
    let x = |v: f32| rect.left() + rect.width() * v.clamp(0., 1.);
    p.rect_filled(rect, 3., IRON);
    if let Some(d) = danger {
        let hot = egui::Rect::from_min_max(egui::pos2(x(d), rect.top()), rect.right_bottom());
        p.rect_filled(hot, 3., egui::Color32::from_rgb(90, 36, 32));
    }
    let wanted = egui::Rect::from_min_max(
        egui::pos2(x(want.0), rect.top()),
        egui::pos2(x(want.1), rect.bottom()),
    );
    p.rect_filled(wanted, 0., egui::Color32::from_rgb(44, 86, 62));
    let filled = egui::Rect::from_min_max(
        egui::pos2(rect.left(), rect.top() + 6.),
        egui::pos2(x(fill), rect.bottom() - 6.),
    );
    p.rect_filled(filled, 2., colour);
    let stroke = egui::Stroke::new(2_f32, egui::Color32::WHITE);
    p.line_segment(
        [egui::pos2(x(fill), rect.top() + 1.), egui::pos2(x(fill), rect.bottom() - 1.)],
        stroke,
    );
}

/// A thin bar that empties as the time runs out.
fn timer(ui: &mut egui::Ui, left: f32) {
    let (bar, _) = ui.allocate_exact_size(egui::vec2(WIDTH, 5.), egui::Sense::hover());
    let p = ui.painter_at(bar);
    p.rect_filled(bar, 2., egui::Color32::from_gray(40));
    let mut fill = bar;
    fill.set_width(bar.width() * left.clamp(0., 1.));
    p.rect_filled(fill, 2., if left < 0.25 { WARN } else { egui::Color32::from_gray(150) });
}

fn hold_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> bool {
    let button =
        egui::Button::new(egui::RichText::new(text).size(18.)).min_size(egui::vec2(170., 34.));
    ui.add_enabled(enabled, button).is_pointer_button_down_on()
}

fn heat_words(fire: Fire) -> (&'static str, &'static str, &'static str) {
    match fire {
        Fire::Pot => ("At a simmer.", "Barely moving: it wants more flame.", "Boiling hard: let the flame sink."),
        Fire::Oven => ("A steady oven.", "The oven is slack: it wants more fire.", "Too fierce: let the fire sink."),
        Fire::Pan => ("Hot and steady.", "The pan is cool: it wants more flame.", "Smoking: let the flame sink."),
    }
}

/// The observer's step: played in real time, then the island hears how it
/// went.
fn play(ui: &mut egui::Ui, feed: &Feed, i: usize, pot: &crate::bridge::StovePot, step: usize) {
    let id = egui::Id::new("stove-game");
    let dt = ui.input(|input| input.stable_dt).min(0.1);
    let kept: Option<Game> = ui.data(|d| d.get_temp(id));
    let skill = feed.view.stove.skill;
    let mut game = match kept {
        Some(game) if game.who == i && game.serial == pot.serial && game.step == step => game,
        _ => {
            let seed = (i as u64) << 24 ^ u64::from(pot.serial) << 4 ^ step as u64;
            Game {
                who: i,
                serial: pot.serial,
                step,
                stage: if step == 0 {
                    Stage::Salt(Salt::new(skill, seed))
                } else {
                    Stage::Heat(Heat::new(skill, seed))
                },
                shown: 0.,
                sent: false,
            }
        }
    };
    let mark = match &mut game.stage {
        Stage::Salt(salt) => {
            ui.label(format!(
                "Season the {}. Hold to pour: the longer it is tipped the faster it runs. Stop inside the green.",
                pot.dish
            ));
            let scale = 1. / 1.1;
            let colour = if salt.off() > OVER {
                BAD
            } else if salt.off() > 0.08 {
                WARN
            } else {
                egui::Color32::from_gray(225)
            };
            strip(
                ui,
                salt.level * scale,
                colour,
                ((salt.target - 0.08) * scale, (salt.target + 0.08) * scale),
                Some((salt.target + OVER) * scale),
            );
            timer(ui, salt.left());
            let live = !salt.done();
            let held = hold_button(ui, "Hold to pour", live);
            if ui
                .add_enabled(live, egui::Button::new("Taste it and leave it there"))
                .clicked()
            {
                salt.stop();
            }
            salt.step(dt, held && live);
            ui.weak("What is in cannot be taken out. It comes to the boil when the bar runs down.");
            salt.done().then(|| salt.mark())
        }
        Stage::Heat(heat) => {
            let (right, low, high) = heat_words(pot.fire);
            ui.label(format!(
                "Mind {}. Hold to turn the flame up, let go and it sinks. Keep the white line in the green.",
                pot.fire.heat()
            ));
            let colour = if heat.burning() {
                BAD
            } else if heat.in_band() {
                GOOD
            } else {
                WARN
            };
            strip(ui, heat.temp, colour, BAND, Some(SCORCH));
            ui.horizontal(|ui| {
                ui.weak("Flame");
                let (bar, _) = ui.allocate_exact_size(egui::vec2(WIDTH - 50., 8.), egui::Sense::hover());
                let p = ui.painter_at(bar);
                p.rect_filled(bar, 2., IRON);
                let mut fill = bar;
                fill.set_width(bar.width() * heat.flame);
                p.rect_filled(fill, 2., egui::Color32::from_rgb(255, 150, 60));
            });
            timer(ui, heat.left());
            ui.label(if heat.burning() {
                egui::RichText::new(high).color(BAD).strong()
            } else if heat.temp > BAND.1 {
                egui::RichText::new(high).color(WARN)
            } else if heat.in_band() {
                egui::RichText::new(right).color(GOOD)
            } else {
                egui::RichText::new(low).color(WARN)
            });
            let live = !heat.done();
            let held = hold_button(ui, "Hold for more flame", live);
            heat.step(dt, held && live);
            ui.weak("The pot follows the flame late, and the draught pushes it about.");
            heat.done().then(|| heat.mark())
        }
    };
    if let Some(mark) = mark {
        ui.label(
            egui::RichText::new(capital(pot.fire.mark_words(step, mark)) + ".")
                .color(match mark {
                    0 => BAD,
                    1 => WARN,
                    _ => GOOD,
                })
                .strong(),
        );
        game.shown += dt;
        if game.shown > 0.9
            && !game.sent
            && feed.input.try_send(Cmd::Stove(StoveCmd::Play(i, mark))).is_ok()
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

/// "a sure hand", by the cook's skill.
fn hand_words(skill: u32) -> &'static str {
    match skill {
        70.. => "a sure hand at the stove",
        50..70 => "a fair hand at the stove",
        32..50 => "an unpractised hand at the stove",
        _ => "a nervous hand at the stove",
    }
}

fn times(n: u32) -> String {
    match n {
        1 => "once".into(),
        2 => "twice".into(),
        n => format!("{n} times"),
    }
}

/// "Wynn has stood over 12 pots: 2 came out exactly right, one caught."
pub fn log_line(n: &str, log: &CookLog) -> Option<String> {
    if log.pots == 0 {
        return None;
    }
    let mut s = format!(
        "{n} has stood over {} at a stove",
        match log.pots {
            1 => "one dish".to_string(),
            k => format!("{k} dishes"),
        }
    );
    let mut parts = vec![];
    if log.fine > 0 {
        parts.push(format!("got it exactly right {}", times(log.fine)));
    }
    if log.caught > 0 {
        parts.push(format!("burnt it {}", times(log.caught)));
    }
    if log.salty > 0 {
        parts.push(format!("oversalted it {}", times(log.salty)));
    }
    match parts.as_slice() {
        [] => {}
        [one] => s.push_str(&format!(", and {one}")),
        [rest @ .., last] => s.push_str(&format!(", {} and {last}", rest.join(", "))),
    }
    s.push('.');
    Some(s)
}

/// The stove card on a resident's panel.
pub fn section(ui: &mut egui::Ui, feed: &Feed, i: usize) {
    let (d, f) = (&feed.data, &feed.view);
    let v = &f.stove;
    let n = first(d.people[i].name.as_str());
    let Some(pot) = &v.pot else {
        // Not at the stove: a line for those who have been.
        if let Some(line) = log_line(n, &v.log) {
            ui.strong("At the stove");
            ui.weak(line);
            if let Some((dish, taste)) = &v.last
                && let Some(aside) = taste.aside()
            {
                ui.weak(format!("The last was the {dish}: {aside}."));
            }
            ui.separator();
        }
        return;
    };
    ui.strong("At the stove");
    let held = v.hand == Some(i);
    let step = pot.marks.len().min(1);
    let due = pot.on + STEPS[step];
    ui.label(format!(
        "{n} has the {} on at {}: {} servings for the table.",
        pot.dish, pot.place, pot.bowls
    ));
    if let Some(&mark) = pot.marks.first() {
        ui.label(format!("{}.", capital(pot.fire.mark_words(0, mark))));
    }
    let waiting = held && v.waiting == Some(step);
    if held && v.waiting == Some(DISH) {
        ui.colored_label(WARN, format!("You have {n}'s spoon, and nothing is seasoned yet."));
        ui.label(format!("What should {n} make? This is what the kitchen can do today."));
        for choice in &v.menu {
            let text = if choice.on {
                format!("Stay with the {}", choice.name)
            } else {
                format!("Make the {} instead", choice.name)
            };
            if ui.button(text).clicked() {
                let dish = (!choice.on).then_some(choice.dish);
                let _ = feed.input.try_send(Cmd::Stove(StoveCmd::Choose(i, dish)));
            }
            for why in &choice.why {
                ui.weak(format!("    {why}"));
            }
        }
    } else if waiting {
        ui.colored_label(WARN, format!("You have {n}'s spoon."));
        play(ui, feed, i, pot, step);
    } else {
        let what = if step == 0 { "the seasoning" } else { pot.fire.heat() };
        if held {
            ui.colored_label(WARN, format!("You have {n}'s spoon."));
            ui.label(format!(
                "Next is {what}, at {}. The clock stops by itself when it comes.",
                clock(due)
            ));
            if v.skipping {
                ui.weak(format!("Running on to {what}..."));
            } else if ui.button(format!("Skip to {what}")).clicked() {
                let _ = feed.input.try_send(Cmd::Stove(StoveCmd::Skip));
            }
        } else {
            ui.label(format!("Next is {what}, at {}.", clock(due)));
        }
    }
    if held {
        if ui.button(format!("Give the spoon back to {n}")).clicked() {
            let _ = feed.input.try_send(Cmd::Stove(StoveCmd::Drop));
        }
    } else {
        if ui.button(format!("Take {n}'s spoon")).clicked() {
            let _ = feed.input.try_send(Cmd::Stove(StoveCmd::Take(i)));
        }
        ui.weak(format!(
            "You season it and mind the heat. How it comes out is real: the table eats it, and a burnt {} loses servings. Give the spoon back whenever you like.",
            pot.fire.vessel()
        ));
    }
    ui.weak(format!("{n} has {} ({} of 90).", hand_words(v.skill), v.skill));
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

#[cfg(test)]
mod tests {
    use super::*;

    fn salt(skill: u32, seed: u64, hand: impl Fn(&Salt, u32) -> (bool, bool)) -> u8 {
        let mut s = Salt::new(skill, seed);
        let mut frame = 0;
        while !s.done() {
            let (held, stop) = hand(&s, frame);
            if stop {
                s.stop();
            }
            s.step(1. / 60., held);
            frame += 1;
            assert!(frame < 60 * 60, "the seasoning never ended");
        }
        s.mark()
    }

    /// Plays the heat with a hand that sees the pot a quarter of a second
    /// late, as a person does.
    fn heat(skill: u32, seed: u64, hand: impl Fn(&Heat) -> bool) -> u8 {
        minded(skill, seed, hand).mark()
    }

    fn minded(skill: u32, seed: u64, hand: impl Fn(&Heat) -> bool) -> Heat {
        let mut h = Heat::new(skill, seed);
        let mut seen = std::collections::VecDeque::from([h.clone()]);
        let mut frame = 0;
        while !h.done() {
            let held = hand(&seen[0]);
            h.step(1. / 60., held);
            seen.push_back(h.clone());
            if seen.len() > 15 {
                seen.pop_front();
            }
            frame += 1;
            assert!(frame < 60 * 60, "the minding never ended");
        }
        h
    }

    fn mean(f: impl Fn(u64) -> u8) -> f32 {
        (0..200).map(|seed| f32::from(f(seed))).sum::<f32>() / 200.
    }

    /// A hand that pours up close and taps the rest in gets it exact or
    /// nearly; one that keeps pouring ruins it; one that never pours is
    /// guesswork. The time always runs out.
    #[test]
    fn seasoning_rewards_a_light_hand() {
        let careful = |s: &Salt, frame: u32| {
            let short = s.target - s.level;
            (short > 0.1 || (short > 0.012 && frame % 12 < 6), short <= 0.012)
        };
        for skill in [20, 50, 85] {
            let light = mean(|seed| salt(skill, seed, careful));
            let heavy = mean(|seed| salt(skill, seed, |_, _| (true, false)));
            let idle = mean(|seed| salt(skill, seed, |_, _| (false, false)));
            println!("skill {skill}: light {light:.2}, heavy {heavy:.2}, idle {idle:.2}");
            assert!(light >= 2.5, "{light}");
            assert_eq!(heavy, 0.);
            assert_eq!(idle, 1.);
        }
        // One long pour stopped a quarter of a second after the mark.
        let late = mean(|seed| salt(40, seed, |s, _| (s.level < s.target + 0.2, false)));
        let prompt = mean(|seed| salt(40, seed, |s, _| (s.level < s.target, false)));
        println!("one pour: stopped late {late:.2}, stopped on the mark {prompt:.2}");
        assert!(late < 1. && prompt >= 2., "{late} {prompt}");
    }

    /// A hand that follows the pot keeps it at the right heat; one that
    /// never lets go burns it; one that never touches it leaves it cold.
    #[test]
    fn heat_rewards_attention() {
        let mid = (BAND.0 + BAND.1) / 2.;
        for skill in [20, 50, 85] {
            let follows = mean(|seed| heat(skill, seed, |h| h.temp + 0.35 * (h.flame - h.temp) < mid));
            let crude = mean(|seed| heat(skill, seed, |h| h.temp < mid));
            let greedy = mean(|seed| heat(skill, seed, |_| true));
            let idle = mean(|seed| heat(skill, seed, |_| false));
            println!(
                "skill {skill}: follows {follows:.2}, crude {crude:.2}, greedy {greedy:.2}, idle {idle:.2}"
            );
            assert!(follows >= 2.5, "{follows}");
            assert!(crude >= 1. && crude < follows, "{crude}");
            assert_eq!(greedy, 0.);
            assert_eq!(idle, 1.);
        }
        // A surer cook's stove is easier in any hand.
        let at = |skill, ahead: f32| {
            (0..200)
                .map(|seed| minded(skill, seed, |h| h.temp + ahead * (h.flame - h.temp) < mid).share())
                .sum::<f32>()
                / 200.
        };
        for ahead in [0., 0.1, 0.2, 0.35] {
            println!(
                "looking {ahead} ahead: at the right heat {:.2} of the time for a new cook, {:.2} for a sure one",
                at(20, ahead),
                at(85, ahead)
            );
        }
        assert!(at(85, 0.2) > at(20, 0.2));
    }

    #[test]
    fn log_lines() {
        assert_eq!(log_line("Wynn", &CookLog::default()), None);
        let log = CookLog { pots: 12, fine: 2, salty: 0, caught: 1 };
        assert_eq!(
            log_line("Wynn", &log).unwrap(),
            "Wynn has stood over 12 dishes at a stove, got it exactly right twice and burnt it once."
        );
        let log = CookLog { pots: 1, fine: 0, salty: 0, caught: 0 };
        assert_eq!(log_line("Wynn", &log).unwrap(), "Wynn has stood over one dish at a stove.");
    }
}
