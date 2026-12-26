//! Close-up of the cook's real batch. Season the pieces, then tend the heat.
//! The island owns the clock, handoff and consequences.

use crate::console::Keys as _;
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

mod batch;
mod board;
mod simmer;
use batch::Batch;

const GOOD: egui::Color32 = egui::Color32::from_rgb(120, 230, 158);
const WARN: egui::Color32 = egui::Color32::from_rgb(255, 208, 114);
const BAD: egui::Color32 = egui::Color32::from_rgb(255, 105, 82);

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn clock(at: u64) -> String {
    format!("{:02}:{:02}", at % 1440 / 60, at % 60)
}

fn play(ui: &mut egui::Ui, feed: &Feed, i: usize, pot: &crate::bridge::StovePot, step: usize) {
    let ctx = ui.ctx();
    let mut space = ctx.available_rect();
    space.max.x = space.right().min(ui.clip_rect().left());
    let size = (space.width() - 16.).min(space.height() - 16.).clamp(180., 440.);
    egui::Area::new("cooktop".into())
        .order(egui::Order::Foreground)
        .movable(false)
        .fixed_pos(space.center() - egui::Vec2::splat(size / 2.))
        .show(ctx, |ui| {
            if step == 0 && board::uses_stock(pot) {
                board::play(ui, size, feed, i, pot);
                return;
            }
            let id = egui::Id::new("stove-game");
            let mut batch: Batch = ctx.data(|d| d.get_temp(id))
                .filter(|b: &Batch| b.key == (i, pot.serial, step) && b.large() == pot.stretch.is_some())
                .unwrap_or_else(|| Batch::new(i, pot.serial, step, feed.view.stove.skill, pot.fire, pot.stretch.is_some()));
            if let Some(command) = batch.show(ui, size, pot)
                && feed.input.try_send(Cmd::Stove(command)).is_ok()
            {
                batch.sent = true;
            }
            ctx.data_mut(|d| d.insert_temp(id, batch));
        });
    ctx.request_repaint();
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
            if let Some(report) = &v.table && !report.is_empty() {
                ui.label(report);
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
    if let Some((extra, salt)) = pot.stretch {
        let result = if salt == 0 { "The salt is in balance again." } else { "The seasoning is milder." };
        ui.colored_label(GOOD, format!("{extra} more servings. {result}"));
    } else if let Some(&mark) = pot.marks.first() {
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
            if ui.key(text).clicked() {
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
            } else if ui.key(format!("Skip to {what}")).clicked() {
                let _ = feed.input.try_send(Cmd::Stove(StoveCmd::Skip));
            }
        } else {
            ui.label(format!("Next is {what}, at {}.", clock(due)));
        }
    }
    if held {
        if ui.key(format!("Give the spoon back to {n}")).clicked() {
            let _ = feed.input.try_send(Cmd::Stove(StoveCmd::Drop));
        }
    } else {
        if ui.key(format!("Take {n}'s spoon")).clicked() {
            let _ = feed.input.try_send(Cmd::Stove(StoveCmd::Take(i)));
        }
        let action = if board::uses_stock(pot) {
            "Slice the salted stock and drag it into the broth. Then stir to keep it simmering."
        } else if pot.fire == Fire::Pot {
            "Season the food, then stir to keep it simmering."
        } else {
            "Season each piece and lift it off the heat when ready."
        };
        ui.weak(format!(
            "{action} A burnt {} loses servings. Give the spoon back whenever you like.",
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
