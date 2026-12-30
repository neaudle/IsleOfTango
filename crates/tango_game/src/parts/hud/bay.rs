// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The parts sheet, up beside the rover while it stands in a workshop: one
//! row to each place a part goes, and in it whatever there is under this roof
//! to put there. A press fits it there and then. Under the rows is what the
//! rover would be with the one the player's hand is on, against what it is.
//! The camera (`camera.rs`) goes round to it as well.

use super::*;
use tango_core::kit::{PARTS, Part, Slot};
use tango_core::rover::RoverSpec;

/// What the sheet has the player's hand on, for the camera.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Bay {
    pub at: Option<Slot>,
}

const GREEN: Color32 = Color32::from_rgb(58, 104, 74);
const RUST: Color32 = Color32::from_rgb(158, 62, 40);
const FAINT: Color32 = Color32::from_rgb(120, 112, 96);
const LINE: Color32 = Color32::from_rgb(200, 188, 160);

/// How wide the sheet is inside its margins, a tag, and the names of the rows.
const WIDE: f32 = 520.0;
const TAG: V2 = V2::new(134.0, 40.0);
const NAMES: f32 = 92.0;

/// Along the foot of the picture, while there is a bay to work in.
pub(super) fn hint(ctx: &egui::Context, play: &Play) {
    if !play.at_the_wheel() || !play.game.in_bay() || play.look.is_some() {
        return;
    }
    let s = super::osd::scale(ctx);
    let text = play.pad.say("[<B>] fit parts", "[D-PAD DOWN] fit parts");
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("bay-hint")));
    let wide = p.layout_no_wrap(text.clone(), mono(18.0 * s), GLOW).size().x;
    let foot = ctx.content_rect().center_bottom() - V2::new(wide * 0.5, 64.0 * s);
    super::osd::letter(&p, foot, 18.0, s, &text, GLOW);
}

/// What one tag in a row stands for.
#[derive(Clone, Copy, PartialEq)]
enum Tag {
    /// On the rover now.
    On,
    /// Here to be fitted.
    Here,
    /// The player has had it, and it is somewhere else.
    Away,
    /// Nobody has brought it in yet.
    Unfound,
}

pub fn bay(ctx: &egui::Context, play: &mut Play) {
    hand::walk(ctx, play);
    if !play.game.in_bay() {
        play.panel = Panel::None;
        return;
    }
    let mut chosen = None;
    // The row and the tag the hand is on.
    let mut held: Option<(Slot, Option<&'static Part>)> = None;
    egui::Area::new(egui::Id::new("bay")).order(egui::Order::Foreground).anchor(Align2::RIGHT_CENTER, [-32.0, 0.0]).show(ctx, |ui| {
        egui::Frame::new().fill(PAPER).stroke(Stroke::new(2.0_f32, FAINT)).corner_radius(3.0).inner_margin(18.0).show(ui, |ui| {
            ui.set_width(WIDE);
            ui.spacing_mut().item_spacing = V2::new(8.0, 7.0);
            ui.label(RichText::new("ROVER PARTS").font(mono(22.0)).color(INK));
            let game = &play.game;
            for slot in Slot::ALL {
                ui.horizontal(|ui| {
                    let (name, _) = ui.allocate_exact_size(V2::new(NAMES, TAG.y), egui::Sense::hover());
                    ui.painter().text(name.left_center(), Align2::LEFT_CENTER, slot.name(), mono(12.0), FAINT);
                    let fitted = game.parts.at(slot);
                    let plain = (None, if fitted.is_none() { Tag::On } else { Tag::Here });
                    let others = PARTS.iter().filter(|p| p.slot == slot).map(|p| {
                        let how = if game.parts.has(p) {
                            Tag::On
                        } else if game.on_hand(p) {
                            Tag::Here
                        } else if game.parts.known(p) {
                            Tag::Away
                        } else {
                            Tag::Unfound
                        };
                        (Some(p), how)
                    });
                    for (part, how) in std::iter::once(plain).chain(others) {
                        let response = tag(ui, part.map_or(slot.plain(), |p| p.name), how);
                        if response.hovered() || ui.memory(|m| m.has_focus(response.id)) {
                            held = Some((slot, part));
                        }
                        if response.clicked() && how == Tag::Here {
                            chosen = Some((slot, part));
                        }
                    }
                });
            }
            ui.add_space(2.0);
            let (rule, _) = ui.allocate_exact_size(V2::new(WIDE, 1.0), egui::Sense::hover());
            ui.painter().rect_filled(rule, 0.0, LINE);
            about(ui, play, held);
            let way_out = play.pad.say("[ESC] drive", "[{B}] drive");
            ui.label(RichText::new(way_out).font(mono(13.0)).color(FAINT));
        });
    });
    if let Some((slot, _)) = held {
        play.bay.at = Some(slot);
    }
    match chosen {
        Some((_, Some(part))) => _ = play.game.fit(part),
        Some((slot, None)) => {
            if let Some(on) = play.game.parts.at(slot) {
                play.game.take_off(on);
            }
        }
        None => {}
    }
}

/// One thing that could go in a row.
fn tag(ui: &mut egui::Ui, name: &str, how: Tag) -> egui::Response {
    let here = matches!(how, Tag::On | Tag::Here);
    let (rect, response) = ui.allocate_exact_size(TAG, if here { egui::Sense::click() } else { egui::Sense::hover() });
    if here {
        hand::mark(ui, &response);
    }
    let p = ui.painter();
    let (fill, ink, line) = match how {
        Tag::On => (GREEN, PAPER, GREEN),
        Tag::Here if response.hovered() => (Color32::from_rgb(250, 245, 230), INK, INK),
        Tag::Here => (Color32::from_rgb(226, 216, 192), INK, FAINT),
        Tag::Away | Tag::Unfound => (Color32::TRANSPARENT, FAINT, LINE),
    };
    p.rect(rect, 3.0, fill, Stroke::new(1.5_f32, line), egui::StrokeKind::Inside);
    let text = if how == Tag::Unfound { "?" } else { name };
    // Long names go on two lines.
    let font = mono(if how == Tag::Unfound { 18.0 } else { 12.5 });
    let laid = p.layout(text.to_owned(), font, ink, TAG.x - 14.0);
    p.galley(Pos2::new(rect.left() + 9.0, rect.center().y - laid.size().y * 0.5), laid, ink);
    response
}

/// What the thing under the hand does, and what the rover would come to.
fn about(ui: &mut egui::Ui, play: &Play, held: Option<(Slot, Option<&'static Part>)>) {
    let game = &play.game;
    let now = &game.rover.spec;
    let (room, _) = ui.allocate_exact_size(V2::new(WIDE, 62.0), egui::Sense::hover());
    let p = ui.painter().clone();
    let line = |k: f32, sign: &str, ink: Color32, text: &str| {
        let at = room.min + V2::new(0.0, 4.0 + k * 20.0);
        p.text(at, Align2::LEFT_TOP, sign, mono(14.0), ink);
        p.text(at + V2::new(if sign.is_empty() { 0.0 } else { 18.0 }, 0.0), Align2::LEFT_TOP, text, mono(13.0), INK);
    };
    let mut tried = None;
    match held {
        Some((_, Some(part))) if game.on_hand(part) => {
            line(0.0, "", INK, part.name);
            line(1.0, "+", GREEN, part.gives);
            line(2.0, "-", RUST, part.takes);
            tried = held;
        }
        Some((_, Some(part))) if game.parts.known(part) => {
            line(0.0, "", INK, part.name);
            line(1.0, "", INK, "You have had this one in. It is somewhere else now.");
        }
        Some((_, Some(_))) => {
            line(0.0, "", INK, "There is one of these out on the island.");
            line(1.0, "", INK, "Carry it in under any workshop roof to fit it.");
        }
        Some((slot, None)) => {
            line(0.0, "", INK, slot.plain());
            line(1.0, "", INK, "What the rover came with.");
            tried = held;
        }
        None => line(0.0, "", INK, "Nothing is fixed for good. It all comes off again."),
    }
    let then = tried.map_or_else(|| now.clone(), |change| RoverSpec::of(&game.parts.with(Some(change))));
    for (name, unit, figure, most) in FIGURES {
        let (a, b) = (figure(now), figure(&then));
        let (row, _) = ui.allocate_exact_size(V2::new(WIDE, 15.0), egui::Sense::hover());
        let mid = row.left_center();
        p.text(mid, Align2::LEFT_CENTER, *name, mono(12.0), FAINT);
        let whole = Rect::from_min_max(Pos2::new(mid.x + NAMES + 8.0, row.top() + 3.0), Pos2::new(row.right() - 104.0, row.bottom() - 3.0));
        p.rect_filled(whole, 2.0, Color32::from_rgb(222, 212, 188));
        let upto = |v: f32| whole.left() + whole.width() * (v / most).clamp(0.0, 1.0);
        let span = |from: f32, to: f32| Rect::from_min_max(Pos2::new(upto(from), whole.top()), Pos2::new(upto(to), whole.bottom()));
        p.rect_filled(span(0.0, a.min(b)), 2.0, INK);
        // More of a good thing is green. Weight is not one.
        let more = if *name == "WEIGHT" { RUST } else { GREEN };
        let less = if *name == "WEIGHT" { GREEN } else { RUST };
        p.rect_filled(span(a.min(b), a.max(b)), 2.0, if b > a { more } else { less });
        let ink = if (b - a).abs() < 0.5 { INK } else if b > a { more } else { less };
        p.text(row.right_center(), Align2::RIGHT_CENTER, format!("{b:.0} {unit}"), mono(12.5), ink);
    }
}

/// A name, what it is counted in, how to read it off a rover, and as much of
/// it as the bar has room for.
type Figure = (&'static str, &'static str, fn(&RoverSpec) -> f32, f32);

const FIGURES: &[Figure] = &[
    ("SPEED", "km/h", |s| s.top_speed() * 3.6, 62.0),
    ("PULL", "N", |s| s.build.motor.torque / s.wheel_radius, 340.0),
    ("CLEARANCE", "cm", |s| s.clearance() * 100.0, 18.0),
    ("CHARGE", "Wh", |s| s.battery_wh, 280.0),
    ("WEIGHT", "kg", |s| s.mass, 48.0),
];

#[test]
fn every_build_fits_on_the_bars() {
    for motor in PARTS.iter().filter(|p| p.slot == Slot::Motor) {
        let all = PARTS.iter().filter(|p| p.slot != Slot::Motor).chain([motor]).fold(tango_core::rover::Build::default(), |b, p| p.on(b));
        let spec = RoverSpec::of(&all);
        for (name, _, figure, most) in FIGURES {
            assert!((0.0..=*most).contains(&figure(&spec)), "{name} is {} with the {}", figure(&spec), motor.name);
        }
    }
}
