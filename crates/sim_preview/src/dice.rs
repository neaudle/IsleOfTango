//! The dice cups as someone watching sees them (`sim_core::cups`).
//!
//! [`section`] is the card on a seated resident's panel: the table, the
//! dice under that resident's own cup and the bids of the round.
//! [`caption`] is the line over the table in the world.

use bevy_egui::egui;
use sim_core::{
    Content,
    cups::{CupsGame, CupsLog, DICE, Phase, bid_words},
};

use crate::Feed;

const WARN: egui::Color32 = crate::theme::LAMP;
const BONE: egui::Color32 = egui::Color32::from_rgb(238, 232, 214);
const INK: egui::Color32 = egui::Color32::from_rgb(30, 32, 38);
const CUP: egui::Color32 = egui::Color32::from_rgb(92, 62, 44);

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn clock(at: u64) -> String {
    format!("{:02}:{:02}", at % 1440 / 60, at % 60)
}

/// One die, or the back of one nobody may see.
fn die(ui: &mut egui::Ui, face: Option<u8>, size: f32, lit: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    let p = ui.painter();
    let Some(face) = face else {
        p.rect_filled(rect.shrink(1.), size * 0.2, CUP);
        return response;
    };
    let fill = if lit { WARN } else { BONE };
    p.rect_filled(rect.shrink(1.), size * 0.2, fill);
    let c = rect.center();
    let o = size * 0.26;
    let dot = |x: f32, y: f32| {
        p.circle_filled(c + egui::vec2(x * o, y * o), size * 0.085, INK);
    };
    if face % 2 == 1 {
        dot(0., 0.);
    }
    if face >= 2 {
        dot(-1., -1.);
        dot(1., 1.);
    }
    if face >= 4 {
        dot(1., -1.);
        dot(-1., 1.);
    }
    if face == 6 {
        dot(-1., 0.);
        dot(1., 0.);
    }
    response
}

/// A row of dice: seen ones with their pips, the rest face down.
fn cup(ui: &mut egui::Ui, dice: &[u8], seen: bool, mark: Option<u8>, size: f32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.;
        for &d in dice {
            die(ui, seen.then_some(d), size, mark == Some(d));
        }
    });
}

fn log_line(n: &str, log: &CupsLog) -> Option<String> {
    if log.games == 0 {
        return None;
    }
    let games = match log.games {
        1 => "one game".to_string(),
        k => format!("{k} games"),
    };
    let mut s = format!("{n} has played {games} of dice cups and won {}.", log.wins);
    if log.known_bluffer() {
        s.push_str(&format!(
            " Caught lying {} times of the {} they were called: the table has stopped believing them.",
            log.caught, log.called
        ));
    } else if log.called > 0 {
        s.push_str(&format!(" Called {} times, caught {}.", log.called, log.caught));
    }
    Some(s)
}

/// The chair a player of a game that is on sits in, by seat.
pub fn seated(feed: &Feed, who: usize) -> Option<usize> {
    let game = feed.view.cups.game.as_ref()?;
    let seat = game.seat_of(who)?;
    let pose = feed.view.poses.get(who)?;
    (pose.act == sim_core::Act::Personal && pose.room == game.room && seat < 4).then_some(seat)
}

/// Where that chair is in the world, and which way its sitter faces.
pub fn seat(feed: &Feed, who: usize) -> Option<(bevy::prelude::Vec3, f64)> {
    use bevy::prelude::Vec3;
    use crate::furniture::{DICE_SEAT_OFFSET, DICE_TABLE};
    let slot = seated(feed, who)?;
    let room = feed.view.poses[who].room;
    // Round the table: left, right, front, back.
    let angle = [std::f64::consts::PI, 0., std::f64::consts::FRAC_PI_2, -std::f64::consts::FRAC_PI_2][slot];
    let local = Vec3::new(
        DICE_TABLE.x + angle.cos() as f32 * DICE_SEAT_OFFSET,
        0.,
        DICE_TABLE.y + angle.sin() as f32 * DICE_SEAT_OFFSET,
    );
    let at = crate::center(&feed.data.rooms[room]) + crate::scene::facing(&feed.data, room) * local;
    Some((at, -feed.data.yaw(room) + angle + std::f64::consts::PI))
}

/// The line over the table in the world: who is playing, and the bid that
/// stands.
pub fn caption(data: &Content, game: &CupsGame) -> (String, String) {
    let name = |i: usize| first(data.people[i].name.as_str());
    let names: Vec<&str> = game.seats.iter().map(|s| name(s.who)).collect();
    let summary = format!("Dice cups: {}", names.join(", "));
    let detail = match game.phase {
        Phase::Waiting => "Waiting for company".to_string(),
        Phase::Gathering => "Sitting down".to_string(),
        Phase::Bidding => match game.bid() {
            Some(b) => format!(
                "{} says {} · {} to answer",
                name(game.seats[b.by].who),
                bid_words(b.count, b.face),
                name(game.seats[game.turn].who)
            ),
            None => format!("Round {} · {} to open", game.round, name(game.seats[game.turn].who)),
        },
        Phase::Over => match game.winner {
            Some(w) => format!("{} won", name(w)),
            None => "Put away".to_string(),
        },
    };
    (summary, detail)
}

/// The cups as they were lifted at the last call, in a sentence.
fn reveal_line(data: &Content, g: &CupsGame) -> Option<String> {
    let r = g.shown.as_ref()?;
    let name = |seat: usize| first(data.people[g.seats[seat].who].name.as_str());
    let there = match r.there {
        0 => "none".to_string(),
        1 => "one".to_string(),
        n => n.to_string(),
    };
    Some(format!(
        "Last call: {} doubted {}'s {}. There {} {there}, so {} lost a die.",
        name(r.caller),
        name(r.bid.by),
        bid_words(r.bid.count, r.bid.face),
        if r.there == 1 { "was" } else { "were" },
        name(r.loser)
    ))
}

/// The dice cups card on a resident's panel.
pub fn section(ui: &mut egui::Ui, feed: &Feed, i: usize) {
    let (d, f) = (&feed.data, &feed.view);
    let v = &f.cups;
    let n = first(d.people[i].name.as_str());
    let seated = v
        .game
        .as_ref()
        .and_then(|g| g.seat_of(i).map(|seat| (g, seat)))
        .filter(|(g, _)| g.live());
    let Some((g, seat)) = seated else {
        // Not at the table: a line for those who have been.
        if let Some(line) = log_line(n, &v.log) {
            ui.strong("Dice cups");
            ui.weak(line);
            ui.separator();
        }
        return;
    };
    ui.strong("At the dice cups");
    let mine = &g.seats[seat].dice;
    let name = |k: usize| first(d.people[g.seats[k].who].name.as_str());
    match g.phase {
        Phase::Waiting => {
            ui.label(format!(
                "{n} has the cups out at the Beer Hall and is waiting for company until {}.",
                clock(g.deadline)
            ));
        }
        Phase::Gathering => {
            let others: Vec<&str> = (0..g.seats.len()).filter(|&k| k != seat).map(name).collect();
            ui.label(format!(
                "{n} is sitting down with {}. The dice are rolled at {}: {DICE} under each cup.",
                others.join(" and "),
                clock(g.deadline)
            ));
        }
        Phase::Bidding | Phase::Over => {
            let mark = g.bid().map(|b| b.face);
            egui::Grid::new("cups table").num_columns(3).spacing([8., 3.]).show(ui, |ui| {
                for (k, s) in g.seats.iter().enumerate() {
                    let me = k == seat;
                    let who = egui::RichText::new(name(k));
                    ui.label(if me { who.strong() } else { who });
                    if s.dice.is_empty() {
                        ui.weak("out");
                    } else {
                        cup(ui, &s.dice, me, mark.filter(|_| me), 18.);
                    }
                    ui.weak(if g.turn == k && !s.dice.is_empty() { "to play" } else { "" });
                    ui.end_row();
                }
            });
            if mine.is_empty() {
                ui.label(format!("{n} is out of dice and watching the rest of it."));
            }
            if g.bids.is_empty() {
                if let Some(line) = reveal_line(d, g) {
                    ui.weak(line);
                }
            } else {
                let said: Vec<String> = g
                    .bids
                    .iter()
                    .map(|b| format!("{}: {}", name(b.by), bid_words(b.count, b.face)))
                    .collect();
                ui.label(format!("Round {}. {}.", g.round, said.join(", then ")));
            }
        }
    }
    ui.weak(format!("{n} is {}.", sim_core::cups::nerve_words(v.nerve)));
    if let Some(line) = log_line(n, &v.log) {
        ui.weak(line);
    }
    ui.separator();
}
