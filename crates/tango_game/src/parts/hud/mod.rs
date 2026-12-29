// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the rover tells its driver: a console of real dials in the corner, and the map, logbook and menu on demand. The view of the world
//! stays clear; warnings light up on it only when they matter.
//!
//! This file holds the look they share and decides which of them are up.
//! Each one draws itself from a file of its own.

mod banner;
mod bench;
mod card;
mod console;
mod dash;
mod glass;
mod icon;
mod instrument;
mod log;
mod map;
mod menu;
mod pointer;
mod rail;
mod signal;
mod speech;
mod switches;
mod tape;
mod traction;
mod cinema;

pub use dash::Dash;
pub(crate) use console::console_scale;
pub use switches::Switches;
pub use tape::{Hands, Tape};
pub use traction::Traction;

use bench::bench;
use card::closer;
use glass::glass;
use instrument::instrument;
use log::log_panel;
pub(crate) use map::chart_focus;
use map::{Chart, map_panel};
use menu::menu_panel;
use pointer::pointer;
use tape::tape;
use cinema::show_cinema;

use crate::{Panel, Play};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Stroke, Vec2 as V2};
use tango_core::cargo::ItemKind;
use tango_core::island::JETTY;
use tango_core::people::Stage;
use tango_core::world::{ Surface, WORLD_D, WORLD_W, World};

const GLOW: Color32 = Color32::from_rgb(200, 255, 90);
const DIM: Color32 = Color32::from_rgb(86, 120, 44);
const AMBER: Color32 = Color32::from_rgb(255, 176, 40);
const CASE: Color32 = Color32::from_rgb(10, 14, 12);
const PAPER: Color32 = Color32::from_rgb(236, 228, 208);
const INK: Color32 = Color32::from_rgb(40, 38, 34);
/// Embossing tape, and the letters pressed up out of it.
const TAPE: Color32 = Color32::from_rgb(20, 20, 18);
const EMBOSS: Color32 = Color32::from_rgb(222, 222, 208);

fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}

pub fn clock_text(play: &Play) -> String {
    island_clock(play.game.clock)
}

fn island_clock(clock: f64) -> String {
    let minute = clock as u64 / 60;
    format!("DAY {} {:02}:{:02}", minute / 1440, minute / 60 % 24, minute % 60)
}

fn case() -> egui::Frame {
    egui::Frame::new()
        .fill(CASE)
        .stroke(Stroke::new(2.0_f32, Color32::from_rgb(52, 58, 50)))
        .corner_radius(5.0)
        .inner_margin(12.0)
}

fn sheet() -> egui::Frame {
    egui::Frame::new()
        .fill(PAPER)
        .stroke(Stroke::new(2.0_f32, Color32::from_rgb(120, 108, 84)))
        .corner_radius(3.0)
        .inner_margin(18.0)
}

/// Laying out the instruments and panels, for whatever wants to run
/// either side of it.
#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Drawing;

pub fn plugin(app: &mut App) {
    app.add_systems(bevy_egui::EguiPrimaryContextPass, draw.in_set(Drawing));
}

pub fn tape_visible(play: &Play) -> bool {
    !play.hide_hud && play.panel == Panel::None && matches!(play.cam, crate::CamMode::Chase | crate::CamMode::Mount)
        && play.bench.is_none() && play.dash != Dash::Quiet && !play.paused && play.assist.is_none()
}

#[cfg(test)]
pub(crate) fn driving_readouts(ctx: &egui::Context, play: &Play) {
    console::switches(ctx, play);
    console::cluster(ctx, play, play.game.rover.forward());
    instrument(ctx, play);
    controls(ctx, play);
}

/// The panels made of buttons. The map needs its printed chart.
pub(crate) fn panels(ctx: &egui::Context, play: &mut Play) {
    rail::walk(ctx, play);
    if play.panel == Panel::Log { log_panel(ctx, play) } else { menu_panel(ctx, play) }
}

fn controls(ctx: &egui::Context, play: &Play) {
    if let Some(a) = &play.assist && play.panel == Panel::None && !play.paused {
        pointer(ctx, &play.game, a, &play.pad);
    } else if tape_visible(play) {
        tape(ctx, play);
    }
}

fn draw(
    mut placement: Local<banner::Placement>,
    heads: Query<(&GlobalTransform, &InheritedVisibility, &crate::people_view::FaceRadius)>,
    mut contexts: EguiContexts,
    mut play: ResMut<Play>,
    mut map: Local<Chart>,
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
        if let tango_core::inspect::Subject::Notice(board, nail) = subject
            && !inspecting
            && let Some(job) = tango_core::board::job(&play.game, board, nail)
        {
            play.game.read_card(job);
        }
    }
    if play.cam == crate::CamMode::Mount && play.assist.is_none() && play.shot.is_none() {
        signal::signal(ctx, play.game.rover.rail, play.switches.time());
        glass(ctx, &play.game.rover, &play.pad);
    }
    if (play.title || play.panel == Panel::None) && play.bench.is_none() {
        let (camera, pose) = *cam;
        let scale = camera.logical_viewport_size().map_or(1.0, |v| ctx.content_rect().width() / v.x);
        let look = |at: Vec3| camera.world_to_viewport(pose, at).ok().map(|p| Pos2::new(p.x, p.y) * scale);
        speech::speech(ctx, &play, pose.translation(), look, *pose.up());
    }
    let cinema = play.cam == crate::CamMode::Cinema && play.shot.is_none();
    if cinema {
        show_cinema(ctx, &play);
    } else if play.panel != Panel::Menu {
        if play.bench.is_none() {
            console::switches(ctx, &play);
            console::cluster(ctx, &play, *cam.1.forward());
            instrument(ctx, &play);
        }
        let driving = play.panel == Panel::None && !play.paused && play.bench.is_none() && play.cam != crate::CamMode::Free;
        if play.pad.active && driving && (play.dash != Dash::Quiet || play.pad.spread > 0.0) {
            rail::rail(ctx, &play);
        }
        if play.panel == Panel::None {
            bench(ctx, &play);
        }
    }
    if !inspecting { controls(ctx, &play); }
    let mini = play.bench.is_none() && !inspecting && play.minimap && play.look.is_none() && play.assist.is_none()
        && matches!(play.cam, crate::CamMode::Mount | crate::CamMode::Chase);
    let timer = play.wait_until.map(|end| {
        let stop = if play.pad.active { "Steer" } else { "Tap a key" };
        format!("{}  »  {}\n{stop} to stop", clock_text(&play), island_clock(end))
    });
    if let Some((text, left)) = play.storage_error.as_ref().map(|e| (e, 1.0))
        .or_else(|| play.banner.as_ref().map(|(text, left)| (text, *left)))
        .or_else(|| timer.as_ref().map(|text| (text, 1.0))) {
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
        placement.show(ctx, text, left, faces, cinema, mini || play.look.is_some());
    } else {
        *placement = Default::default();
    }
    // The chart is drawn while the driver is busy with other things.
    map.start(&play.game.world);
    map.sheets(ctx, false);
    match play.panel {
        Panel::Log | Panel::Menu => panels(ctx, &mut play),
        Panel::None if !mini => {}
        Panel::Map | Panel::None => {
            let sheets = map.sheets(ctx, true).expect("the chart is drawn when asked for");
            map_panel(ctx, &mut play, sheets);
        }
    }
    Ok(())
}

fn visibility_text(metres: f32) -> String {
    if metres >= 950.0 { format!("{:.0} km", metres / 1000.0) } else { format!("{:.0} m", (metres / 50.0).round() * 50.0) }
}

