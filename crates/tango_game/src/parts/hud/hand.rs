// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Getting about the panels of buttons with a controller.

use super::{AMBER, Play};
use crate::pad::{Btn, Nav};
use bevy_egui::egui::{self, Rect, Stroke, StrokeKind};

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
