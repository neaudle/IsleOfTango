// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the rover tells its driver: a small readout that goes along with it, and
//! the map and menu on demand. The view of the world stays clear.
//!
//! This file holds the look they share and decides which of them are up.
//! Each one draws itself from a file of its own.

mod banner;
mod bay;
mod card;
mod chomp;
mod glass;
mod hand;
mod instrument;
mod map;
mod menu;
mod osd;
mod signal;
mod speech;
mod cinema;
mod waiting;

pub use bay::{Bay, bay};
pub use signal::Supply;

use card::closer;
use glass::glass;
pub use map::Chart;
pub(crate) use map::flag_at;
use map::{Sheets, map_panel};
use menu::menu_panel;
use osd::osd;
use cinema::show_cinema;
use waiting::passing;

use crate::{Panel, Play};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Stroke, Vec2 as V2};
use tango_core::cargo::ItemKind;
use tango_core::island::JETTY;
use tango_core::world::{ Surface, WORLD_D, WORLD_W, World};

const RED: Color32 = Color32::from_rgb(196, 58, 44);
const GLOW: Color32 = Color32::from_rgb(236, 238, 230);
const DIM: Color32 = Color32::from_rgb(168, 170, 162);
const AMBER: Color32 = Color32::from_rgb(255, 176, 40);
const CASE: Color32 = Color32::from_rgb(14, 14, 13);
const PAPER: Color32 = Color32::from_rgb(236, 228, 208);
const INK: Color32 = Color32::from_rgb(40, 38, 34);
/// Embossing tape, and the letters pressed up out of it.
const TAPE: Color32 = Color32::from_rgb(20, 20, 18);
const EMBOSS: Color32 = Color32::from_rgb(222, 222, 208);

fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}

pub fn clock_text(play: &Play) -> String {
    let minute = play.game.clock as u64 / 60;
    format!("DAY {} {:02}:{:02}", minute / 1440, minute / 60 % 24, minute % 60)
}

fn case() -> egui::Frame {
    egui::Frame::new()
        .fill(CASE)
        .stroke(Stroke::new(2.0_f32, Color32::from_rgb(56, 56, 54)))
        .corner_radius(5.0)
        .inner_margin(12.0)
}

/// Laying out the instruments and panels, for whatever wants to run
/// either side of it.
#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Drawing;

pub fn plugin(app: &mut App) {
    app.add_systems(bevy_egui::EguiPrimaryContextPass, draw.in_set(Drawing));
}

#[cfg(test)]
pub(crate) fn driving_readouts(ctx: &egui::Context, play: &Play) {
    osd(ctx, play, None);
}

/// The panels made of buttons.
pub(crate) fn panels(ctx: &egui::Context, play: &mut Play) {
    hand::walk(ctx, play);
    menu_panel(ctx, play)
}

fn draw(
    mut cinema_start: Local<Option<f64>>,
    mut placement: Local<banner::Placement>,
    heads: Query<(&GlobalTransform, &InheritedVisibility, &crate::people_view::FaceRadius)>,
    mut contexts: EguiContexts,
    mut play: ResMut<Play>,
    mut sheets: Local<Sheets>,
    cam: Single<(&Camera, &GlobalTransform), With<crate::MainCam>>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    if play.hide_hud {
        return Ok(());
    }
    let inspecting = play.aim.is_some();
    if let Some(cursor) = play.aim {
        card::sight(ctx, cursor, play.preview.is_some());
    }
    let subject = if inspecting { play.preview } else { play.look };
    if let Some(subject) = subject.filter(|_| play.panel == Panel::None) {
        let mark = tango_core::inspect::place_of(&play.game, subject).and_then(|(at, size)| {
            let (camera, pose) = *cam;
            let middle = camera.world_to_viewport(pose, at).ok()?;
            let edge = camera.world_to_viewport(pose, at + pose.up() * size).ok()?;
            let scale = ctx.content_rect().width() / camera.logical_viewport_size()?.x;
            Some((middle * scale, middle.distance(edge) * scale))
        });
        closer(ctx, &play.game, subject, mark, &play.pad, inspecting);
    }
    if play.cam == crate::CamMode::Mount && play.shot.is_none() {
        let rover = &play.game.rover;
        signal::signal(ctx, rover.fed(), play.supply.time());
        glass(ctx, &play.game.rover, &play.pad);
    }
    if play.title || play.panel == Panel::None {
        let (camera, pose) = *cam;
        let scale = camera.logical_viewport_size().map_or(1.0, |v| ctx.content_rect().width() / v.x);
        let look = |at: Vec3| camera.world_to_viewport(pose, at).ok().map(|p| Pos2::new(p.x, p.y) * scale);
        speech::speech(ctx, &play, pose.translation(), look, *pose.up());
        if play.panel == Panel::None && play.chomping() && !inspecting && play.look.is_none() {
            chomp::marks(ctx, &play, look);
        }
    }
    let cinema = play.cam == crate::CamMode::Cinema && play.shot.is_none();
    if cinema {
        let now = ctx.input(|i| i.time);
        let start = *cinema_start.get_or_insert(now);
        show_cinema(ctx, &play, (now - start) as f32);
    } else {
        *cinema_start = None;
    }
    if play.panel == Panel::None && matches!(play.cam, crate::CamMode::Mount | crate::CamMode::Chase) {
        // Just clear of the wheels, wherever they are in the picture.
        let under = (play.cam == crate::CamMode::Chase).then(|| {
            let (camera, pose) = *cam;
            let at = play.game.shown_rover().0;
            let middle = camera.world_to_viewport(pose, at).ok()?;
            let edge = camera.world_to_viewport(pose, at + pose.up() * 0.42).ok()?;
            let scale = ctx.content_rect().width() / camera.logical_viewport_size()?.x;
            Some(Pos2::new(middle.x, middle.y + middle.distance(edge)) * scale)
        }).flatten();
        osd(ctx, &play, under);
    }
    if let Some((text, left)) = play.storage_error.as_ref().map(|e| (e, 1.0))
        .or_else(|| play.banner.as_ref().map(|(text, left)| (text, *left))) {
        let (camera, pose) = *cam;
        let faces = heads.iter().filter_map(|(head, visible, radius)| {
            if !visible.get() {
                return None;
            }
            let at = head.translation();
            let center = camera.world_to_viewport(pose, at).ok()?;
            let edge = camera.world_to_viewport(pose, at + pose.up() * radius.0).ok()?;
            let scale = ctx.content_rect().width() / camera.logical_viewport_size()?.x;
            Some(Rect::from_center_size(Pos2::new(center.x, center.y) * scale, V2::splat(2.0 * center.distance(edge) * scale)))
        });
        placement.show(ctx, text, left, faces, play.look.is_some());
    } else {
        *placement = Default::default();
    }
    passing(ctx, &play);
    bay::hint(ctx, &play);
    sheets.start(&play.game.world);
    match play.panel {
        Panel::Menu => panels(ctx, &mut play),
        Panel::Bay => bay(ctx, &mut play),
        Panel::Map => map_panel(ctx, &mut play, &mut sheets),
        Panel::None => {}
    }
    Ok(())
}
