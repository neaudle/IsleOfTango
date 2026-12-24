//! The dice cups as the observer sees and plays them (`sim_core::cups`).
//!
//! [`section`] is the card on a seated resident's panel: the table, the
//! dice under that resident's own cup, the bids of the round, and, with the
//! cup in the observer's hand, the choice between a raise and a call.
//! [`Pick`] is the bid being put together, kept apart from the drawing so it
//! can be tested without a window. [`caption`] is the line over the table in
//! the world.

use bevy_egui::egui;
use sim_core::{
    Content,
    cups::{Bid, CupsGame, CupsLog, DICE, Move, Phase, Read, at_least, bid_words, holds, legal},
};

use crate::{
    Feed,
    bridge::{Cmd, CupsCmd},
};

const GOOD: egui::Color32 = egui::Color32::from_rgb(120, 210, 150);
const WARN: egui::Color32 = egui::Color32::from_rgb(255, 208, 114);
const BAD: egui::Color32 = egui::Color32::from_rgb(235, 110, 95);
const BONE: egui::Color32 = egui::Color32::from_rgb(238, 232, 214);
const INK: egui::Color32 = egui::Color32::from_rgb(30, 32, 38);
const CUP: egui::Color32 = egui::Color32::from_rgb(92, 62, 44);

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn clock(at: u64) -> String {
    format!("{:02}:{:02}", at % 1440 / 60, at % 60)
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// A chance in plain words.
pub fn odds_words(p: f32) -> &'static str {
    match p {
        p if p >= 0.97 => "certain",
        p if p >= 0.8 => "very likely",
        p if p >= 0.6 => "likely",
        p if p >= 0.45 => "about even",
        p if p >= 0.3 => "about one in three",
        p if p >= 0.17 => "about one in five",
        p if p >= 0.05 => "a long shot",
        p if p > 0. => "next to impossible",
        _ => "impossible",
    }
}

/// The bid the observer is putting together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pick {
    /// The turn it was started for: the round and how many bids were in.
    turn: (usize, u32, usize),
    pub count: u8,
    pub face: u8,
}

impl Pick {
    /// The smallest raise that leans on the dice in hand: the face they
    /// hold most of, at the lowest count that is still a raise.
    pub fn start(who: usize, round: u32, prev: Option<Bid>, bids: usize, mine: &[u8], total: u8) -> Self {
        let face = (1..=6u8)
            .max_by_key(|&f| (holds(mine, f), f))
            .unwrap_or(1);
        let count = match prev {
            None => holds(mine, face).max(1),
            Some(b) if face > b.face => b.count,
            Some(b) => b.count + 1,
        };
        let mut pick = Pick { turn: (who, round, bids), count: count.min(total.max(1)), face };
        if !legal(prev, pick.count, pick.face, total) {
            // Only a higher face is left at this count.
            if let Some(face) = (1..=6u8).find(|&f| legal(prev, pick.count, f, total)) {
                pick.face = face;
            }
        }
        pick
    }

    /// One die more or fewer, kept within what is on the table.
    pub fn step(&mut self, by: i8, total: u8) {
        self.count = (i16::from(self.count) + i16::from(by)).clamp(1, i16::from(total.max(1))) as u8;
    }

    /// The chance this bid is really there, by the dice in hand alone.
    pub fn odds(&self, mine: &[u8], total: u8) -> f32 {
        let unknown = u32::from(total).saturating_sub(mine.len() as u32);
        at_least(unknown, i32::from(self.count) - i32::from(holds(mine, self.face))) as f32
    }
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

/// What the resident makes of the bid they have to answer.
fn read_lines(data: &Content, n: &str, read: &Read, bid: Bid) -> Vec<(String, egui::Color32)> {
    let who = first(data.people[read.bidder].name.as_str());
    let body = data.bodies[data.people[read.bidder].body].key.as_str();
    let words = bid_words(bid.count, bid.face);
    let mut lines = vec![(
        format!(
            "{who} says {words}. From the dice under {n}'s cup alone, that is {}.",
            odds_words(read.odds)
        ),
        egui::Color32::from_gray(225),
    )];
    match read.tell {
        Some(true) => lines.push((
            format!(
                "{who}'s {}. {n} has seen that before: {who} is not holding a single {}.",
                sim_core::cups::tell_words(body),
                bid_words(1, bid.face).trim_start_matches("one ")
            ),
            WARN,
        )),
        Some(false) => lines.push((
            format!("{who} looks easy about it. {n} would say {who} is holding at least one."),
            GOOD,
        )),
        None => {}
    }
    if read.doubted {
        lines.push((format!("{who} has been caught lying at this table more often than not."), WARN));
    }
    lines
}

/// The observer's move: a call, or a raise put together die by die.
fn play(ui: &mut egui::Ui, feed: &Feed, i: usize, g: &CupsGame, mine: &[u8]) {
    let (d, v) = (&feed.data, &feed.view.cups);
    let n = first(d.people[i].name.as_str());
    let total = g.total();
    let prev = g.bid();
    let id = egui::Id::new("cups-pick");
    let kept: Option<Pick> = ui.data(|data| data.get_temp(id));
    let turn = (i, g.round, g.bids.len());
    let mut pick = match kept {
        Some(pick) if pick.turn == turn => pick,
        _ => Pick::start(i, g.round, prev, g.bids.len(), mine, total),
    };
    if let Some(b) = prev {
        if let Some(read) = &v.read {
            for (line, colour) in read_lines(d, n, read, b) {
                ui.colored_label(colour, line);
            }
        }
        let bidder = first(d.people[g.seats[b.by].who].name.as_str());
        if ui
            .button(format!("Call {bidder} a liar"))
            .on_hover_text(
                "Every cup is lifted. If the bid is not there, they lose a die; if it is, you do",
            )
            .clicked()
        {
            let _ = feed.input.try_send(Cmd::Cups(CupsCmd::Play(i, Move::Call)));
        }
        ui.weak("Or raise: more dice, or as many of a higher face.");
    } else {
        ui.label(format!("{n} opens the round. Say how many of one face are under all the cups together."));
    }
    ui.horizontal(|ui| {
        if ui.button("−").clicked() {
            pick.step(-1, total);
        }
        ui.label(egui::RichText::new(pick.count.to_string()).size(18.).strong());
        if ui.button("+").clicked() {
            pick.step(1, total);
        }
        ui.label("of");
        ui.spacing_mut().item_spacing.x = 3.;
        for face in 1..=6u8 {
            if die(ui, Some(face), 24., pick.face == face).clicked() {
                pick.face = face;
            }
        }
    });
    let ok = legal(prev, pick.count, pick.face, total);
    let words = bid_words(pick.count, pick.face);
    let held = holds(mine, pick.face);
    ui.weak(format!(
        "{n} holds {} of them. With {} dice out of sight, {words} is {}.",
        match held {
            0 => "none".to_string(),
            k => k.to_string(),
        },
        total.saturating_sub(mine.len() as u8),
        odds_words(pick.odds(mine, total))
    ));
    if ui.add_enabled(ok, egui::Button::new(format!("Bid {words}"))).clicked() {
        let _ = feed
            .input
            .try_send(Cmd::Cups(CupsCmd::Play(i, Move::Bid(pick.count, pick.face))));
    }
    if !ok {
        ui.colored_label(BAD, "That does not raise the last bid.");
    }
    ui.data_mut(|data| data.insert_temp(id, pick));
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
    let held = v.hand == Some(i);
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
    let waiting = held && v.waiting && g.seats[g.turn].who == i && g.phase == Phase::Bidding;
    if waiting {
        ui.colored_label(WARN, format!("You have {n}'s cup, and it is {n}'s turn."));
        play(ui, feed, i, g, mine);
    } else if held {
        ui.colored_label(WARN, format!("You have {n}'s cup."));
        if g.phase == Phase::Bidding && !mine.is_empty() {
            ui.label("The clock stops by itself when the bidding comes round.");
        }
        if v.skipping {
            ui.weak(format!("Running on to {n}'s turn..."));
        } else if !mine.is_empty() && ui.button(format!("Skip to {n}'s turn")).clicked() {
            let _ = feed.input.try_send(Cmd::Cups(CupsCmd::Skip));
        }
    }
    if held {
        if ui.button(format!("Give the cup back to {n}")).clicked() {
            let _ = feed.input.try_send(Cmd::Cups(CupsCmd::Drop));
        }
    } else if !mine.is_empty() || g.phase != Phase::Bidding {
        if ui.button(format!("Take {n}'s cup")).clicked() {
            let _ = feed.input.try_send(Cmd::Cups(CupsCmd::Take(i)));
        }
        ui.weak(format!(
            "You bid and call for {n}. You see what {n} sees: their own dice, the odds, and whatever they catch in a face they know. The dice lost and the game won are theirs. Give the cup back whenever you like."
        ));
    }
    ui.weak(format!("{n} is {}.", sim_core::cups::nerve_words(v.nerve)));
    if let Some(line) = log_line(n, &v.log) {
        ui.weak(line);
    }
    if let Some((who, why)) = &v.note
        && *who == i
    {
        ui.colored_label(WARN, capital(why));
    }
    ui.separator();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bid offered first is always one that may be made, leans on the
    /// dice in hand, and the stepper never leaves the table.
    #[test]
    fn the_first_pick_is_a_raise() {
        let hands: [&[u8]; 4] = [&[2, 2, 5], &[6], &[1, 3, 4], &[6, 6, 6]];
        for mine in hands {
            for total in [mine.len() as u8 + 1, 6, 12] {
                let open = Pick::start(0, 1, None, 0, mine, total);
                assert!(legal(None, open.count, open.face, total), "{open:?}");
                assert!(holds(mine, open.face) > 0);
                for count in 1..total {
                    for face in 1..=6 {
                        let b = Bid::new(count, face, 1);
                        let pick = Pick::start(0, 1, Some(b), 1, mine, total);
                        assert!(legal(Some(b), pick.count, pick.face, total), "{b:?} {pick:?}");
                    }
                }
                let mut pick = open;
                pick.step(-9, total);
                assert_eq!(pick.count, 1);
                pick.step(100, total);
                assert_eq!(pick.count, total);
            }
        }
        let pick = Pick::start(0, 1, None, 0, &[2, 2, 5], 6);
        assert_eq!((pick.count, pick.face), (2, 2));
        assert!((pick.odds(&[2, 2, 5], 6) - 1.).abs() < 1e-6);
        assert_eq!(odds_words(0.42), "about one in three");
        assert_eq!(odds_words(0.), "impossible");
    }
}
