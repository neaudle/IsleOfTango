//! The stove card on a resident's panel: what is on, and how their dishes
//! have come out.

use bevy_egui::egui;
use sim_core::stove::{CookLog, STEPS};

use crate::Feed;

const GOOD: egui::Color32 = egui::Color32::from_rgb(120, 230, 158);

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn clock(at: u64) -> String {
    format!("{:02}:{:02}", at % 1440 / 60, at % 60)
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
    let what = if step == 0 { "the seasoning" } else { pot.fire.heat() };
    ui.label(format!("Next is {what}, at {}.", clock(due)));
    ui.weak(format!("{n} has {} ({} of 90).", hand_words(v.skill), v.skill));
    if let Some(line) = log_line(n, &v.log) {
        ui.weak(line);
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
