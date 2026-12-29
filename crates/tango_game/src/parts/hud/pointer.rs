// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The pointer that works the claw in assist.

use super::*;

mod sounding;
use tango_core::kit::{Fitting, pennant_colour};

fn part_label(part: Fitting, tag: &str, pad: &crate::pad::Pad) -> String {
    match part {
        Fitting::Rack => "LID RACK   Keeps cargo aboard".into(),
        Fitting::Screen => pad.say("NOSE SCREEN   <E> / <G> show signs", "NOSE SCREEN   Shows signs"),
        Fitting::Lamps => pad.say("LAMP BAR   <H> lights the road", "LAMP BAR   Lights the road"),
        Fitting::Pennant => format!("{} PENNANT   Flies on the aerial", pennant_colour(tag).to_uppercase()),
        Fitting::Axle => "TRAILING AXLE   Two more driven wheels".into(),
        Fitting::Tracks => "TRACKS   For ground that swallows a wheel".into(),
        Fitting::Blower => "BLOWER  Cools a hot drive".into(),
        Fitting::Winch => pad.say("LINE WINCH   <2> throws its hook", "LINE WINCH   Throws a hook"),
        Fitting::Crane => "CRANE   Bolts on at a charging post".into(),
        Fitting::Pack => "SECOND PACK   Shares the load with the rover's own".into(),
        Fitting::Generator => "GENERATOR   Charges on petrol, and wakes the street".into(),
        Fitting::Motors => "HAUL MOTOR   Pulls harder, heats faster".into(),
        Fitting::Front => "FRONT AXLE   The pair that steers".into(),
        Fitting::Back => "BACK AXLE   Carries the load".into(),
        Fitting::Drive => "DRIVE   Turns one axle, front or back".into(),
        Fitting::Battery => "ROVER BATTERY   What it all runs on".into(),
        Fitting::Rear => "SECOND DRIVE   All four wheels pull".into(),
        Fitting::Pump => "TYRE PUMP   Road / soft on the move".into(),
        Fitting::Gauge => "AIR GAUGE   Live tyre pressure".into(),
        Fitting::Locks => "DIFF LOCKS   Go in with crawl".into(),
        Fitting::Relays => "RELAY BOX   Works one thing by another".into(),
        Fitting::Meters => "METER BOX   Three more meters for the panel".into(),
        Fitting::Drone => pad.say("HELPER DRONE   <O> sends it up", "HELPER DRONE   Fetches small things"),
        Fitting::Gearbox if tag == "kit-manual" => "MANUAL BOX   Three gears you change yourself".into(),
        Fitting::Gearbox => "AUTO BOX   Three gears that change by themselves".into(),
        Fitting::Controller if tag == "kit-race" => "RACE CONTROL   Quick, and quickly hot".into(),
        Fitting::Controller => "FIELD CONTROL   Runs the motor cool".into(),
    }
}

pub(super) fn pointer(ctx: &egui::Context, game: &tango_core::game::Game, a: &crate::assist::Assist, pad: &crate::pad::Pad) {
    let rect = ctx.content_rect();
    let mut pos = rect.center() + V2::new(a.cursor.x, a.cursor.y) * rect.height();
    let arm = &game.arm;
    let paint = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("pointer")));
    let submerged = game.rover.flooded;
    if submerged {
        sounding::draw(&paint, rect, game, a);
    }
    let mut detail = None;
    let (label, colour) = if let Some(bite) = arm.bite {
        // Closing the jaws stops aiming. Keep the callout on the actual
        // hold as the rover moves, even if the fingers start to drag.
        let camera = a.camera(game);
        let v = camera.rotation.inverse() * (Vec3::from(bite.at) - camera.translation);
        let focal = rect.height() / (2.0 * (crate::assist::FOV * 0.5).tan());
        pos = rect.shrink(12.0).clamp(rect.center() + V2::new(v.x, -v.y) * (focal / (-v.z).max(0.05)));
        let dragging = bite.hold.is_some() && arm.strain >= 1.0;
        let state = if dragging { "SLIPPING" } else { "HOLDING" };
        let keys = pad.say("<F> haul   <R> push   RMB release", "{LB} haul   {RB} push   {A} release");
        (format!("{state}   {keys}"), if dragging { AMBER } else { GLOW })
    } else if !a.active {
        if submerged && arm.held.is_none() {
            ("Aim for shallower ground".to_owned(), PAPER)
        } else {
            ("Move to aim".to_owned(), PAPER)
        }
    } else if let Some(aim) = a.pick(game) {
        if submerged && aim.name == "GROUND" && arm.held.is_none() {
            detail = Some(sounding::reading(game, aim.point));
        }
        let gap = arm.grip(&game.rover).distance(aim.point);
        if let Some(landing) = aim.landing {
            let camera = a.camera(game);
            let focal = rect.height() / (2.0 * (crate::assist::FOV * 0.5).tan());
            let outline = landing.corners.map(|corner| {
                let v = camera.rotation.inverse() * (corner - camera.translation);
                rect.center() + V2::new(v.x, -v.y) * (focal / -v.z)
            });
            let ink = if landing.caution || arm.solve(&game.rover, aim.point).is_none() { AMBER } else { GLOW };
            for stroke in [Stroke::new(3.5_f32, CASE), Stroke::new(1.5_f32, ink)] {
                paint.add(egui::Shape::closed_line(outline.to_vec(), stroke));
            }
        }
        // Keep the clearance and grip warnings even when we know what it does.
        let part = aim.item.and_then(|i| {
            let it = &game.items[i];
            Fitting::of(it.kind).map(|f| (f, it.tag))
        });
        if let Some((f, tag)) = part {
            detail = Some(part_label(f, tag, pad));
        }
        // A parcel says who it is for.
        let name = match aim.item.and_then(|i| game.addressed(i)) {
            Some(e) => format!("{} for {}", aim.name, game.people[e.who].name.to_uppercase()),
            None if part.is_some() => "CLAW".to_owned(),
            None if submerged && aim.name == "GROUND" && game.world.ground(aim.point.x, aim.point.z).surface == Surface::Water => "BED".to_owned(),
            None if aim.name == "GROUND" => game.world.ground(aim.point.x, aim.point.z).surface.name().to_owned(),
            None => aim.name.to_owned(),
        };
        if arm.solve(&game.rover, aim.point).is_none() {
            (format!("{}   Out of reach", name), AMBER)
        } else if gap > 0.025 {
            (format!("{}   {:.0} cm", name, gap * 100.0), PAPER)
        } else if let Some(i) = aim.item && arm.grasp_width(&game.items[i], &game.rover).is_none() {
            (format!("{name}   Too wide   {} to turn", pad.say("<Z> / <X>", "{LB} / {RB}")), AMBER)
        } else if aim.item.is_some() {
            (format!("{name}   {} to grab", pad.say("Click", "{A}")), GLOW)
        } else if arm.held.is_some() {
            (format!("{name}   {} to drop", pad.say("Right click", "{A}")), if aim.landing.is_some_and(|l| l.caution) { AMBER } else { GLOW })
        } else if arm.contact(&game.world, &game.rover).is_some() {
            (format!("{name}   {} to bite", pad.say("Click", "{A}")), GLOW)
        } else if aim.name == "GROUND" {
            (format!("{name}   No hold"), AMBER)
        } else {
            (name, GLOW)
        }
    } else {
        ("Blocked".to_owned(), AMBER)
    };
    paint.circle_stroke(pos, 8.0, Stroke::new(5.0_f32, CASE));
    paint.circle_stroke(pos, 8.0, Stroke::new(2.0_f32, colour));
    paint.circle_filled(pos, 2.0, colour);
    let label = match detail {
        Some(line) => format!("{line}\n{label}"),
        None => label,
    };
    let text = paint.layout_no_wrap(label, mono(14.0), colour);
    let right = pos.x >= rect.center().x;
    let x = if right { pos.x + 96.0 } else { pos.x - 96.0 - text.size().x };
    let x = x.clamp(10.0, (rect.right() - text.size().x - 10.0).max(10.0));
    let y = if pos.y < 120.0 { pos.y + 74.0 } else { pos.y - 88.0 };
    let bubble = Rect::from_min_size(Pos2::new(x, y), text.size());
    let end = bubble.clamp(pos);
    let line = [pos + (end - pos).normalized() * 10.0, end];
    paint.line_segment(line, Stroke::new(3.0_f32, CASE));
    paint.line_segment(line, Stroke::new(1.0_f32, colour));
    paint.rect_filled(bubble.expand(5.0), 4.0, CASE);
    paint.galley(bubble.min, text, colour);
    egui::Area::new(egui::Id::new("assist")).anchor(Align2::RIGHT_BOTTOM, [-18.0, -18.0]).show(ctx, |ui| {
        case().show(ui, |ui| {
            ui.label(RichText::new(pad.say("ALT orbit    <Q> manual arm", "HOLD RS orbit    {Y} by hand")).font(mono(14.0)).color(GLOW));
        });
    });
}

