// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The strip of tape over the driver's panel that shows which switch a
//! controller's D-pad has hold of: one label at rest, spread out into its
//! neighbours with both ways it can be thrown while it is being used.
//! And getting about the panels with a controller.

use super::{AMBER, EMBOSS, Play, TAPE, mono};
use crate::pad::{Btn, Nav, Switch, row};
use bevy_egui::egui::{self, Color32, Pos2, Rect, Stroke, StrokeKind, Vec2 as V2};

const HEIGHT: f32 = 22.0;
/// How many labels either side of the one in hand.
const BESIDE: i32 = 2;

pub(super) fn rail(ctx: &egui::Context, play: &Play) {
    let spread = play.pad.spread > 0.0;
    // In manual the D-pad turns the claw.
    if !spread && play.mouse_arm {
        return;
    }
    egui::Area::new(egui::Id::new("rail")).fixed_pos(super::panel::space(ctx, play).left_top() - V2::new(0.0, HEIGHT * 2.0 + 12.0)).interactable(false).show(ctx, |ui| {
        let (rect, _) = ui.allocate_exact_size(V2::new(420.0, HEIGHT * 2.0 + 4.0), egui::Sense::hover());
        let p = ui.painter();
        let chosen = play.pad.switch;
        let foot = rect.bottom() - HEIGHT * 0.5;
        if !spread {
            let x = chip(p, Pos2::new(rect.left(), foot), "D-PAD", true, 1.0);
            chip(p, Pos2::new(x - 3.0, foot), &chosen.label(play), false, 1.0);
            return;
        }
        let row = row(play);
        let at = row.iter().position(|s| *s == chosen).unwrap_or(0) as i32;
        // A short row is shown once over, never round and round.
        let beside = BESIDE.min((row.len() as i32 - 1) / 2);
        let mut x = rect.left();
        for k in -beside..=beside {
            let switch = row[(at + k).rem_euclid(row.len() as i32) as usize];
            let left = x;
            x = chip(p, Pos2::new(x, foot), &switch.label(play), k == 0, if k.abs() == BESIDE { 0.55 } else { 0.85 }) + 4.0;
            if k == 0 {
                ways(p, Pos2::new(left, foot - HEIGHT - 2.0), switch, play);
            }
        }
    });
}

/// What up and down do to the switch in hand, over its label.
fn ways(p: &egui::Painter, at: Pos2, switch: Switch, play: &Play) {
    let (up, down) = switch.ways(play);
    let mut x = at.x;
    for (arrow, word) in [("\u{25b2}", up), ("\u{25bc}", down)] {
        if !word.is_empty() {
            x = chip(p, Pos2::new(x, at.y), &format!("{arrow} {word}"), false, 1.0) + 3.0;
        }
    }
}

/// One label with its left-hand end at `at`; gives back where it ends.
fn chip(p: &egui::Painter, at: Pos2, text: &str, bright: bool, opacity: f32) -> f32 {
    let (paper, ink) = if bright { (EMBOSS, TAPE) } else { (TAPE, EMBOSS) };
    let text = p.layout_no_wrap(text.to_owned(), mono(13.0), ink.gamma_multiply(opacity));
    let rect = Rect::from_min_size(Pos2::new(at.x, at.y - HEIGHT * 0.5), V2::new(text.size().x + 14.0, HEIGHT));
    p.rect_filled(rect.translate(V2::new(1.5, 2.0)), 1.0, Color32::from_black_alpha((90.0 * opacity) as u8));
    p.rect_filled(rect, 1.0, paper.gamma_multiply(opacity));
    p.galley(rect.center() - text.size() * 0.5, text, ink);
    rect.right()
}

/// Take a controller's moves to the open panel: the D-pad goes from button
/// to button and A presses the one it is on.
pub(super) fn walk(ctx: &egui::Context, play: &mut Play) {
    use egui::FocusDirection as To;
    let moves = std::mem::take(&mut play.pad.nav);
    // Focus can also sit on the panel's own background, which is no use.
    let was = ctx.data(|d| d.get_temp::<Hand>(hand())).unwrap_or_default();
    // An arrow key takes hold of the first button too. From there the arrows
    // and Enter are egui's own.
    let arrows = [egui::Key::ArrowUp, egui::Key::ArrowDown, egui::Key::ArrowLeft, egui::Key::ArrowRight];
    let reaching = play.pad.active || ctx.input(|i| arrows.into_iter().any(|k| i.key_pressed(k)));
    ctx.data_mut(|d| d.insert_temp(hand(), if reaching && was != Hand::OnButton { Hand::Looking } else { Hand::Away }));
    if !play.pad.active || was != Hand::OnButton {
        return;
    }
    for nav in moves {
        match nav {
            Nav::Press => ctx.input_mut(|i| {
                i.events.push(egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
            }),
            Nav::Go(way) => ctx.memory_mut(|m| {
                m.move_focus(match way {
                    Btn::Up => To::Up,
                    Btn::Down => To::Down,
                    Btn::Left => To::Left,
                    _ => To::Right,
                });
            }),
        }
    }
}

/// Where a controller's hand is on an open panel.
#[derive(Clone, Copy, PartialEq, Default)]
enum Hand {
    #[default]
    Away,
    /// It takes the first button that comes along.
    Looking,
    OnButton,
}

fn hand() -> egui::Id {
    egui::Id::new("pad-hand")
}

/// Offer a button to a controller: every button on a panel goes through
/// here. The one it is on is ringed and kept in sight.
pub(super) fn mark(ui: &egui::Ui, button: &egui::Response) {
    mark_at(ui, button, button.rect);
}

/// The same for a button drawn a little away from where it is pressed.
pub(super) fn mark_at(ui: &egui::Ui, button: &egui::Response, drawn: Rect) {
    let looking = ui.ctx().data(|d| d.get_temp::<Hand>(hand())) == Some(Hand::Looking);
    if looking && button.enabled() {
        button.request_focus();
    }
    // Asked of the memory, not the button: that one says no whenever the
    // window is behind another, or there is no window, as in a playtest.
    if ui.memory(|m| m.has_focus(button.id)) {
        ui.ctx().data_mut(|d| d.insert_temp(hand(), Hand::OnButton));
        ui.painter().rect_stroke(drawn.expand(3.0), 3.0, Stroke::new(2.5_f32, AMBER), StrokeKind::Outside);
        if button.gained_focus() {
            button.scroll_to_me(Some(egui::Align::Center));
        }
    }
}
