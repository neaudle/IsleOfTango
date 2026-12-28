// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the rover tells its driver: one small phosphor instrument in the
//! corner, and the map, logbook and menu on demand. The view of the world
//! stays clear; warnings appear on the instrument only when they matter.

mod traction;
pub use traction::Traction;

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

fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}

pub fn clock_text(play: &Play) -> String {
    let m = play.game.minute_of_day() as u32;
    format!("DAY {} {:02}:{:02}", play.game.day(), m / 60, m % 60)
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

/// Paints the island chart once: ground colour with hill shading.
fn chart(world: &World) -> egui::ColorImage {
    let (w, h) = (1024usize, 512usize);
    let mut rgb = Vec::with_capacity(w * h * 3);
    let m = WORLD_W / w as f32;
    for py in 0..h {
        for px in 0..w {
            let (x, z) = (px as f32 * m, py as f32 * m);
            let g = world.land(x, z);
            let mut c = world.colour(x, z, &g);
            if let Some(level) = g.water {
                let deep = ((level - g.height) / 14.0).clamp(0.0, 1.0);
                c = [0.62 - 0.2 * deep, 0.74 - 0.16 * deep, 0.76 - 0.1 * deep];
            } else {
                let shade = (0.8 + (world.land_height(x - 6.0, z - 6.0) - world.land_height(x + 6.0, z + 6.0)) / 6.0 * 0.4).clamp(0.45, 1.25);
                // Washed out towards paper, like a printed chart.
                for v in &mut c {
                    *v = (*v * shade) * 0.6 + 0.36;
                }
            }
            rgb.extend(c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
        }
    }
    egui::ColorImage::from_rgb([w, h], &rgb)
}

pub fn draw(mut contexts: EguiContexts, mut play: ResMut<Play>, mut map: Local<Option<egui::TextureHandle>>, cam: Single<(&Camera, &GlobalTransform), With<crate::MainCam>>) -> Result {
    let ctx = contexts.ctx_mut()?;
    if play.hide_hud {
        return Ok(());
    }
    if let Some(subject) = play.look.filter(|_| play.panel == Panel::None) {
        let mark = tango_core::inspect::place_of(&play.game, subject).and_then(|(at, size)| {
            let (camera, pose) = *cam;
            let middle = camera.world_to_viewport(pose, at).ok()?;
            let edge = camera.world_to_viewport(pose, at + pose.up() * size).ok()?;
            Some((middle, middle.distance(edge)))
        });
        closer(ctx, &play.game, subject, mark);
    }
    if play.cam == crate::CamMode::Mount && play.assist.is_none() && play.shot.is_none() {
        glass(ctx, &play.game.rover);
    }
    let tv = play.cam == crate::CamMode::Tv && play.shot.is_none();
    if tv {
        television(ctx, &play);
    } else {
        instrument(ctx, &play);
        if let Some(row) = play.bench.filter(|_| play.panel == Panel::None) {
            bench(ctx, &play.game, row);
        }
    }
    if let Some((text, left)) = &play.banner {
        let fade = (left / 0.6).clamp(0.0, 1.0);
        egui::Area::new(egui::Id::new("banner")).anchor(Align2::CENTER_TOP, [0.0, 34.0]).show(ctx, |ui| {
            case().multiply_with_opacity(fade).show(ui, |ui| {
                ui.set_max_width(620.0);
                ui.label(RichText::new(text).font(mono(20.0)).color(GLOW.gamma_multiply(fade)));
            });
        });
    }
    if let Some(a) = &play.assist && play.panel == Panel::None && !play.paused {
        pointer(ctx, &play.game, a);
    } else if play.age < 20.0 && play.panel == Panel::None && !tv && play.bench.is_none() {
        let fade = ((20.0 - play.age) / 2.0).clamp(0.0, 1.0);
        egui::Area::new(egui::Id::new("hint")).anchor(Align2::RIGHT_BOTTOM, [-18.0, -18.0]).show(ctx, |ui| {
            ui.label(
                RichText::new("W A S D drive   MOUSE arm   Q assist   R F boom   Z X turn   LMB grab / RMB drop   E G screen   I look closer   M map   ESC menu")
                    .font(mono(14.0))
                    .color(Color32::WHITE.gamma_multiply(fade * 0.85)),
            );
        });
    }
    let mini = play.minimap && play.look.is_none() && play.assist.is_none()
        && matches!(play.cam, crate::CamMode::Mount | crate::CamMode::Chase);
    match play.panel {
        Panel::Log => log_panel(ctx, &play),
        Panel::Menu => menu_panel(ctx, &mut play),
        Panel::None if !mini => {}
        Panel::Map | Panel::None => {
            let texture = map.get_or_insert_with(|| ctx.load_texture("chart", chart(&play.game.world), egui::TextureOptions::LINEAR));
            let id = texture.id();
            map_panel(ctx, &mut play, id);
        }
    }
    Ok(())
}

fn pointer(ctx: &egui::Context, game: &tango_core::game::Game, a: &crate::assist::Assist) {
    let rect = ctx.content_rect();
    let pos = rect.center() + V2::new(a.cursor.x, a.cursor.y) * rect.height();
    let arm = &game.arm;
    let paint = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("pointer")));
    let (label, colour) = if !a.active {
        ("Move to aim".to_owned(), PAPER)
    } else if let Some(aim) = a.pick(game) {
        let gap = arm.grip(&game.rover).distance(aim.point);
        if let Some(landing) = aim.landing && !game.rover.flooded {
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
        // A parcel says who it is for.
        let name = match aim.item.and_then(|i| game.addressed(i)) {
            Some(e) => format!("{} for {}", aim.name, game.people[e.who].name.to_uppercase()),
            None => aim.name.to_owned(),
        };
        if game.rover.flooded {
            ("Arm offline".to_owned(), AMBER)
        } else if arm.solve(&game.rover, aim.point).is_none() {
            (format!("{}   Out of reach", name), AMBER)
        } else if gap > 0.025 {
            (format!("{}   {:.0} cm", name, gap * 100.0), PAPER)
        } else if let Some(i) = aim.item && arm.grasp_width(&game.items[i], &game.rover).is_none() {
            (format!("{}   Too wide   Z / X to turn", name), AMBER)
        } else if aim.item.is_some() {
            (format!("{}   Click to grab", name), GLOW)
        } else if arm.held.is_some() {
            (format!("{}   Right click to drop", name), if aim.landing.is_some_and(|l| l.caution) { AMBER } else { GLOW })
        } else {
            (name, GLOW)
        }
    } else {
        ("Blocked".to_owned(), AMBER)
    };
    paint.circle_stroke(pos, 8.0, Stroke::new(5.0_f32, CASE));
    paint.circle_stroke(pos, 8.0, Stroke::new(2.0_f32, colour));
    paint.circle_filled(pos, 2.0, colour);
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
            ui.label(RichText::new("ALT orbit    Q manual crane").font(mono(14.0)).color(GLOW));
        });
    });
}

/// The card for whatever is being looked at closely, and four corner
/// ticks round the thing itself so there is no doubt which it is.
fn closer(ctx: &egui::Context, game: &tango_core::game::Game, subject: tango_core::inspect::Subject, mark: Option<(Vec2, f32)>) {
    let card = tango_core::inspect::card(game, subject);
    if let Some((at, size)) = mark {
        let painter = ctx.layer_painter(egui::LayerId::background());
        let r = size.clamp(16.0, 150.0);
        let tick = (r * 0.35).clamp(6.0, 22.0);
        let stroke = Stroke::new(2.0_f32, GLOW.gamma_multiply(0.85));
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let corner = Pos2::new(at.x + sx * r, at.y + sy * r);
            painter.line_segment([corner, corner - V2::new(sx * tick, 0.0)], stroke);
            painter.line_segment([corner, corner - V2::new(0.0, sy * tick)], stroke);
        }
    }
    let soft = Color32::from_rgb(168, 196, 132);
    egui::Area::new(egui::Id::new("closer")).anchor(Align2::RIGHT_TOP, [-18.0, 18.0]).show(ctx, |ui| {
        case().show(ui, |ui| {
            ui.set_width(350.0);
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.label(RichText::new(card.title.to_uppercase()).font(mono(18.0)).color(GLOW));
            ui.label(RichText::new(&card.kind).font(mono(12.0)).color(DIM));
            ui.add_space(5.0);
            for line in &card.now {
                ui.label(RichText::new(line).font(mono(13.0)).color(GLOW));
            }
            if !card.about.is_empty() {
                ui.add_space(5.0);
            }
            for line in &card.about {
                ui.label(RichText::new(line).font(mono(12.5)).color(soft));
            }
            if !card.past.is_empty() {
                ui.add_space(6.0);
                let (rect, _) = ui.allocate_exact_size(V2::new(350.0, 1.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 0.0, DIM.gamma_multiply(0.6));
                ui.add_space(3.0);
            }
            for (when, what) in &card.past {
                ui.label(RichText::new(when).font(mono(10.5)).color(DIM));
                ui.label(RichText::new(what).font(mono(12.5)).color(soft));
            }
            if card.earlier > 0 {
                ui.label(RichText::new(format!("and {} earlier", card.earlier)).font(mono(10.5)).color(DIM));
            }
            ui.add_space(5.0);
            ui.label(RichText::new("[I] next   [ESC] put away").font(mono(11.0)).color(DIM));
        });
    });
}

/// Tango TV's dressing: a station mark, and a lower third that says who is
/// on and what they are doing. The picture itself is left alone.
fn television(ctx: &egui::Context, play: &Play) {
    let Some(tv) = &play.tv else {
        return;
    };
    let white = Color32::from_rgb(244, 240, 228);
    let shade = Color32::from_black_alpha(150);
    let plate = |fill: Color32| egui::Frame::new().fill(fill).corner_radius(3.0).inner_margin(egui::Margin::symmetric(10, 5));
    egui::Area::new(egui::Id::new("tv-mark")).anchor(Align2::LEFT_TOP, [22.0, 20.0]).show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            plate(Color32::from_rgb(196, 58, 44)).show(ui, |ui| {
                ui.label(RichText::new("TANGO TV").font(mono(15.0)).color(white).strong());
            });
            plate(shade).show(ui, |ui| {
                let state = if play.paused { "PAUSED" } else if play.rate > 1 { "LIVE  \u{00bb}" } else { "LIVE" };
                ui.label(RichText::new(format!("{state}  \u{00b7}  {}", clock_text(play))).font(mono(15.0)).color(white));
            });
        });
    });
    if let Some(story) = &tv.now {
        egui::Area::new(egui::Id::new("tv-third")).anchor(Align2::LEFT_BOTTOM, [22.0, -26.0]).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            // A change of subject fades its name in.
            let fade = (tv.with_for / 0.5).clamp(0.0, 1.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                plate(PAPER.gamma_multiply(fade)).show(ui, |ui| {
                    ui.label(RichText::new(story.name.to_uppercase()).font(mono(22.0)).color(INK.gamma_multiply(fade)).strong());
                });
                if !story.role.is_empty() {
                    plate(shade).show(ui, |ui| {
                        ui.label(RichText::new(&story.role).font(mono(14.0)).color(white.gamma_multiply(0.85 * fade)));
                    });
                }
            });
            plate(shade).show(ui, |ui| {
                ui.set_max_width(640.0);
                ui.label(RichText::new(&story.line).font(mono(16.0)).color(white.gamma_multiply(fade)));
            });
        });
    }
    egui::Area::new(egui::Id::new("tv-keys")).anchor(Align2::RIGHT_BOTTOM, [-22.0, -26.0]).show(ctx, |ui| {
        plate(shade).show(ui, |ui| {
            let staying = if tv.pinned { "A D someone else   W let the island choose" } else { "A D pick somebody" };
            ui.label(RichText::new(format!("{staying}   TAB faster   N rover")).font(mono(13.0)).color(white.gamma_multiply(0.8)));
        });
    });
}

/// The spanners are out: four settings, five holes each, and what the
/// machine measures at with them. It says what changed, not what to choose.
fn bench(ctx: &egui::Context, game: &tango_core::game::Game, row: usize) {
    use tango_core::setup::{Dial, REACH};
    let spec = &game.rover.spec;
    let here = game.rover.pos.xz();
    let post = game.world.places.iter().filter(|p| p.charger || p.name == JETTY).min_by(|a, b| a.pos.distance(here).total_cmp(&b.pos.distance(here)));
    egui::Area::new(egui::Id::new("bench")).anchor(Align2::RIGHT_BOTTOM, [-18.0, -18.0]).show(ctx, |ui| {
        case().show(ui, |ui| {
            ui.set_width(372.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new("SETUP").font(mono(16.0)).color(GLOW));
                if let Some(p) = post {
                    ui.label(RichText::new(p.name.to_uppercase()).font(mono(13.0)).color(DIM));
                }
            });
            for (k, dial) in Dial::ALL.into_iter().enumerate() {
                let chosen = k == row;
                let colour = if chosen { GLOW } else { DIM };
                let hole = game.setup.get(dial);
                let (low, high) = dial.ends();
                // What a tape measure or a spring balance would say right now.
                let measure = match dial {
                    Dial::Ride => format!("{:>3.0} cm belly", (spec.ride_height() + spec.body_offset.y - spec.body_half.y) * 100.0),
                    Dial::Springs => format!("{:>3.1} N/mm", spec.spring / 1000.0),
                    Dial::Wheelbase => format!("{:>3.0} cm axles", (spec.wheels[2].attach.z - spec.wheels[0].attach.z) * 100.0),
                    Dial::Gearing => format!("{:>3.0} N {:>2.0} km/h", spec.stall_torque * 4.0 / spec.wheel_radius, spec.free_speed * spec.wheel_radius * 3.6 * 0.91),
                };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if chosen { ">" } else { " " }).font(mono(13.0)).color(GLOW));
                    ui.label(RichText::new(format!("{:<11}", dial.name())).font(mono(13.0)).color(colour));
                    ui.label(RichText::new(format!("{low:>5}")).font(mono(11.0)).color(DIM));
                    let (rect, _) = ui.allocate_exact_size(V2::new(62.0, 14.0), egui::Sense::hover());
                    let painter = ui.painter();
                    for (n, v) in (-REACH..=REACH).enumerate() {
                        let cell = Rect::from_min_size(rect.min + V2::new(n as f32 * 12.6, 1.0), V2::new(10.0, 12.0));
                        if v == hole {
                            painter.rect_filled(cell, 1.0, colour);
                        } else {
                            painter.rect_filled(cell, 1.0, Color32::from_rgb(24, 30, 24));
                            if v == 0 {
                                // The hole it left the depot in.
                                painter.rect_filled(Rect::from_center_size(cell.center(), V2::splat(3.0)), 0.0, DIM);
                            }
                        }
                    }
                    ui.label(RichText::new(format!("{high:<5}")).font(mono(11.0)).color(DIM));
                    ui.label(RichText::new(measure).font(mono(13.0)).color(colour));
                });
            }
            let (text, colour) = if game.fitting { ("WINDING...", AMBER) } else { ("W S choose   A D a hole   U hang them up", DIM) };
            ui.label(RichText::new(text).font(mono(13.0)).color(colour));
        });
    });
}

fn instrument(ctx: &egui::Context, play: &Play) {
    let rover = &play.game.rover;
    egui::Area::new(egui::Id::new("instrument")).anchor(Align2::LEFT_BOTTOM, [18.0, -18.0]).show(ctx, |ui| {
        case().show(ui, |ui| {
            ui.set_width(214.0);
            ui.spacing_mut().item_spacing.y = 5.0;
            let kmh = rover.vel.length() * 3.6;
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{kmh:>3.0}")).font(mono(40.0)).color(GLOW));
                ui.vertical(|ui| {
                    ui.add_space(8.0);
                    ui.label(RichText::new("km/h").font(mono(13.0)).color(DIM));
                    let gear = if rover.throttle < -0.05 && rover.speed() < 0.3 { "REV" } else { "" };
                    ui.label(RichText::new(gear).font(mono(13.0)).color(AMBER));
                });
                play.traction.draw(ui, rover);
            });
            // Charge as a row of segments.
            let charge = rover.charge();
            ui.horizontal(|ui| {
                ui.label(RichText::new("BATT").font(mono(13.0)).color(DIM));
                let (rect, _) = ui.allocate_exact_size(V2::new(112.0, 14.0), egui::Sense::hover());
                let painter = ui.painter();
                for k in 0..12 {
                    let lit = (k as f32 + 0.5) / 12.0 <= charge;
                    let colour = if !lit {
                        Color32::from_rgb(24, 30, 24)
                    } else if charge < 0.2 {
                        AMBER
                    } else {
                        GLOW
                    };
                    painter.rect_filled(Rect::from_min_size(rect.min + V2::new(k as f32 * 9.4, 1.0), V2::new(7.4, 12.0)), 1.0, colour);
                }
                ui.label(RichText::new(format!("{:>3.0}%", charge * 100.0)).font(mono(13.0)).color(GLOW));
            });
            let under = traction::footing(rover);
            let sky = play.game.sky;
            // Wet ground grips differently: say so where the surface is named.
            let soaked = sky.wet > 0.35 && rover.wheels.iter().any(|w| w.grounded && w.surface.wet().0 != 0.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{:>4.0} W", rover.power_w.max(0.0))).font(mono(13.0)).color(DIM));
                if soaked {
                    ui.label(RichText::new("WET").font(mono(13.0)).color(AMBER));
                }
                ui.label(RichText::new(under).font(mono(13.0)).color(GLOW));
            });
            if let Some(word) = sky.word() {
                ui.label(RichText::new(format!("{word}  VIS {}", visibility_text(sky.visibility()))).font(mono(13.0)).color(DIM));
            }
            let drive = rover.drive;
            let temp = drive.temperature();
            let mode = format!("{:?}", drive.mode).to_uppercase();
            let status = if drive.limited() { "LIMIT" } else { "DRIVE" };
            ui.label(RichText::new(format!("[Y] {mode:<6} {status} {temp:>2.0}°C"))
                .font(mono(13.0)).color(if temp >= 65.0 { AMBER } else { GLOW }));
            let tyres = rover.tyres;
            let mode = if tyres.soft { "TYRES SOFT" } else { "TYRES ROAD" };
            let changing = tyres.pressure() != tyres.target();
            let status = if changing {
                if tyres.soft {
                    "VENT > SOFT"
                } else if rover.flooded || rover.battery_wh <= 0.0 {
                    "PUMP OFF"
                } else {
                    "PUMP > ROAD"
                }
            } else { mode };
            ui.label(RichText::new(format!("[B] {:>2.0} kPa  {status}", tyres.pressure()))
                .font(mono(13.0)).color(if changing { AMBER } else { GLOW }));
            ui.label(RichText::new(clock_text(play)).font(mono(13.0)).color(DIM));
            // Warnings only when there is something to act on.
            let warning = if rover.flooded {
                Some("FLOODED  hold BACKSPACE")
            } else if rover.tipped() {
                Some("OVER  hold T to right")
            } else if rover.battery_wh <= 0.0 {
                Some("BATTERY FLAT  limping")
            } else if play.game.charging {
                Some("CHARGING")
            } else if play.recover_hold > 0.0 {
                Some("CALLING FOR RECOVERY...")
            } else {
                None
            };
            if let Some(text) = warning {
                ui.label(RichText::new(text).font(mono(13.0)).color(AMBER));
            }
            if play.bench.is_none() && play.game.at_post() {
                ui.label(RichText::new("[U] spanners on the post").font(mono(13.0)).color(DIM));
            }
            // The arm: what the claw has, and when the shoulder is at its limit.
            let arm = &play.game.arm;
            if let Some(item) = arm.held.and_then(|h| play.game.items.get(h.item)) {
                let colour = if arm.strain > 0.9 { AMBER } else { GLOW };
                ui.label(RichText::new(format!("CLAW  {} {:.0} kg", item.kind.name(), item.mass)).font(mono(13.0)).color(colour));
            }
            // Whose things are aboard, and which way they are.
            let mut drops: Vec<(Vec2, String)> = Vec::new();
            for i in (0..play.game.items.len()).filter(|&i| play.game.aboard(i)) {
                if let Some(e) = play.game.addressed(i).filter(|e| e.find) {
                    // Nothing on it says whose it is.
                    ui.label(RichText::new(format!("ABOARD  {}", e.what)).font(mono(13.0)).color(GLOW));
                } else if let Some(e) = play.game.addressed(i) {
                    let p = &play.game.people[e.who];
                    ui.label(RichText::new(format!("ABOARD  {} for {}", e.what, p.name.to_uppercase())).font(mono(13.0)).color(GLOW));
                    drops.push((p.at(), p.name.to_uppercase()));
                } else if let Some(hole) = play.game.wants_boards().map(|h| play.game.holes[h]).filter(|_| play.game.items[i].kind == ItemKind::Boards) {
                    let what = tango_core::walls::name(&play.game, hole.ob);
                    ui.label(RichText::new(format!("ABOARD  boards for {}", what.to_uppercase())).font(mono(13.0)).color(GLOW));
                    drops.push((hole.foot(&play.game.world).xz(), what.to_uppercase()));
                }
            }
            if arm.strain > 0.9 {
                ui.label(RichText::new("ARM AT ITS LIMIT  draw it in").font(mono(13.0)).color(AMBER));
            }
            let pack = play.game.item_of(ItemKind::Battery);
            let loaded = pack.is_some_and(|i| play.game.aboard(i));
            let jetty = play.game.world.places.iter().find(|p| p.name == JETTY);
            let here = Vec2::new(rover.pos.x, rover.pos.z);
            if jetty.is_some_and(|p| p.pos.distance(here) < p.radius) {
                let (text, colour) = if play.game.jetty_powered() {
                    ("JETTY CHARGER ONLINE", GLOW)
                } else if loaded {
                    ("CHARGER DEAD  set the battery in its cradle", AMBER)
                } else {
                    ("CHARGER DEAD  its cradle is empty", AMBER)
                };
                ui.label(RichText::new(text).font(mono(13.0)).color(colour));
            }
            // The ferry, while the rover is on it or waiting at a slip.
            let ferry = play.game.ferry;
            let slip = [false, true].into_iter().find(|&east| tango_core::island::on_slip(east, 20.0, 0.0).distance(here) < 45.0);
            let minute = play.game.minute_of_day();
            let line = if play.game.on_ferry() {
                Some(match ferry.berth {
                    Some(_) => format!("FERRY  sails {}", tango_core::ferry::hhmm(ferry.next.1)),
                    None => {
                        let left = (if ferry.eastbound { 1.0 - ferry.across } else { ferry.across }) * tango_core::ferry::CROSSING;
                        format!("FERRY  under way  {:.0} min", left.ceil())
                    }
                })
            } else {
                slip.map(|east| match ferry.berth {
                    Some(side) if side == east => format!("FERRY IN  sails {}", tango_core::ferry::hhmm(ferry.next.1)),
                    _ => format!("FERRY AWAY  next from here {}", tango_core::ferry::hhmm(tango_core::ferry::next_from(east, minute))),
                })
            };
            if let Some(text) = line {
                ui.label(RichText::new(text).font(mono(13.0)).color(if ferry.warning() { AMBER } else { GLOW }));
                if play.game.parked() {
                    ui.label(RichText::new(if play.rate > 1 { "[TAB] time passing..." } else { "[TAB] hold to pass the time" }).font(mono(13.0)).color(DIM));
                }
            }
            let delivery = jetty.filter(|_| loaded && !play.game.jetty_powered()).map(|p| (p.pos, "JETTY".to_owned()));
            for (pin, label) in delivery.into_iter().chain(drops).chain(play.pin.map(|p| (p, "PIN".to_owned()))) {
                let to = pin - here;
                let bearing = to.x.atan2(-to.y) - rover.heading();
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(V2::splat(18.0), egui::Sense::hover());
                    let c = rect.center();
                    let dir = V2::new(bearing.sin(), -bearing.cos());
                    let side = V2::new(-dir.y, dir.x);
                    ui.painter().add(egui::Shape::convex_polygon(
                        vec![c + dir * 8.0, c - dir * 6.0 + side * 5.0, c - dir * 6.0 - side * 5.0],
                        GLOW,
                        Stroke::NONE,
                    ));
                    ui.label(RichText::new(format!("{label} {:.0} m", to.length())).font(mono(13.0)).color(GLOW));
                });
            }
        });
    });
    screen_mirror(ctx, play);
    if play.paused && play.panel != Panel::Menu && !play.still {
        egui::Area::new(egui::Id::new("paused")).anchor(Align2::CENTER_CENTER, [0.0, -120.0]).show(ctx, |ui| {
            case().show(ui, |ui| {
                ui.label(RichText::new("PAUSED").font(mono(22.0)).color(GLOW));
            });
        });
    }
}

/// What the screen on the nose is showing, since the driver sits behind it:
/// a small round repeater beside the instrument, with the dial's four
/// detents round its rim.
fn screen_mirror(ctx: &egui::Context, play: &Play) {
    use tango_core::face::{DIAL, GRID, Sign};
    let face = &play.game.face;
    egui::Area::new(egui::Id::new("face")).anchor(Align2::LEFT_BOTTOM, [270.0, -18.0]).show(ctx, |ui| {
        let (rect, _) = ui.allocate_exact_size(V2::new(84.0, 118.0), egui::Sense::hover());
        let painter = ui.painter();
        let c = rect.center_top() + V2::new(0.0, 42.0);
        painter.circle_filled(c, 41.0, Color32::from_rgb(52, 58, 50));
        painter.circle_filled(c, 37.0, CASE);
        // A sign glows full once it has been up long enough to be read.
        let read = face.sign == Sign::Eyes || face.showing().is_some();
        let colour = if read { GLOW } else { DIM };
        let pitch = 4.6;
        let origin = c - V2::splat(pitch * (GRID as f32 - 1.0) * 0.5);
        for (y, row) in play.game.face_glyph().iter().enumerate() {
            for x in 0..GRID {
                let at = origin + V2::new(x as f32, y as f32) * pitch;
                if (at - c).length() > 33.0 {
                    continue;
                }
                let lit = row >> (GRID - 1 - x) & 1 == 1;
                painter.circle_filled(at, if lit { 2.1 } else { 0.9 }, if lit { colour } else { Color32::from_rgb(24, 30, 24) });
            }
        }
        // The dial: a notch for each detent, the lit one where it rests.
        let at = DIAL.iter().position(|s| *s == face.sign).unwrap_or(0);
        for k in 0..DIAL.len() {
            let x = c.x + (k as f32 - (DIAL.len() as f32 - 1.0) * 0.5) * 13.0;
            let notch = Rect::from_center_size(Pos2::new(x, c.y + 51.0), V2::new(9.0, 5.0));
            painter.rect_filled(notch, 1.0, if k == at { GLOW } else { Color32::from_rgb(52, 58, 50) });
        }
        if face.sign != Sign::Eyes || play.age < 20.0 {
            let keys = Rect::from_center_size(Pos2::new(c.x, c.y + 67.0), V2::new(74.0, 17.0));
            painter.rect_filled(keys, 3.0, CASE);
            painter.text(keys.center(), Align2::CENTER_CENTER, "G <  > E", mono(13.0), GLOW);
        }
    });
}

// A north-up clipping of the same chart. Without GPS the paper stays
// still until a pin moves or another landmark enters the book.
fn chart_focus(play: &Play) -> Vec2 {
    if play.gps {
        let r = play.game.rover.pos;
        return Vec2::new(r.x, r.z);
    }
    play.pin.or_else(|| {
        play.game.found.iter().zip(&play.game.world.places)
            .filter_map(|(time, place)| time.map(|t| (t, place.pos)))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, pos)| pos)
    }).unwrap_or(tango_core::island::START)
}

fn map_panel(ctx: &egui::Context, play: &mut Play, texture: egui::TextureId) {
    let screen = ctx.content_rect();
    if play.panel == Panel::None {
        let width = (screen.width() * 0.25).min(screen.height() * 0.45).clamp(160.0, 320.0);
        egui::Area::new(egui::Id::new("minimap")).anchor(Align2::RIGHT_TOP, [-18.0, 18.0])
            .interactable(false).show(ctx, |ui| {
                sheet().inner_margin(5.0).show(ui, |ui| {
                    let (rect, _) = ui.allocate_exact_size(V2::new(width, width * 0.68), egui::Sense::hover());
                    let scale = width / 800.0;
                    let focus = chart_focus(play);
                    let origin = rect.center() - V2::new(focus.x, focus.y) * scale;
                    draw_chart(&ui.painter_at(rect), play, texture, origin, scale, true);
                    let footer = ui.allocate_space(V2::new(width, 14.0)).1;
                    let mode = if play.gps { "GPS" } else if play.pin.is_some() { "PIN" } else { "LANDMARK" };
                    ui.painter().text(footer.left_center(), Align2::LEFT_CENTER, format!("N ↑   {mode}"), mono(12.0), INK);
                    scale_bar(ui.painter(), footer.right_center(), 200.0 * scale, "200 m");
                });
            });
        return;
    }
    let width = (screen.width() - 64.0).min((screen.height() - 100.0) * WORLD_W / WORLD_D).clamp(200.0, 1240.0);
    let size = V2::new(width, width * WORLD_D / WORLD_W);
    egui::Area::new(egui::Id::new("map")).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        sheet().show(ui, |ui| {
            let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
            let painter = ui.painter_at(rect);
            let scale = rect.width() / WORLD_W;
            draw_chart(&painter, play, texture, rect.min, scale, false);
            let n = rect.right_top() + V2::new(-28.0, 54.0);
            painter.line_segment([n, n + V2::new(0.0, -24.0)], Stroke::new(2.0_f32, INK));
            painter.text(n + V2::new(0.0, -30.0), Align2::CENTER_BOTTOM, "N", FontId::proportional(14.0), INK);
            scale_bar(&painter, rect.right_bottom() - V2::new(16.0, 16.0), 1000.0 * scale, "1 km");
            if response.clicked() && let Some(pos) = response.interact_pointer_pos() {
                let p = Vec2::new((pos.x - rect.min.x) / scale, (pos.y - rect.min.y) / scale);
                play.toggle_pin(p);
            }
            ui.set_max_width(width);
            ui.horizontal_wrapped(|ui| {
                ui.visuals_mut().override_text_color = Some(INK);
                ui.label(RichText::new(clock_text(play)).font(mono(13.0)));
                ui.separator();
                ui.label("Click to drop or lift a pin");
                ui.separator();
                let gps = play.gps;
                ui.checkbox(&mut play.gps, if gps { "GPS on" } else { "GPS off" });
                let button = if play.minimap { "Hide mini map" } else { "Show mini map" };
                if ui.button(RichText::new(format!("{button}   Shift+M")).color(PAPER)).clicked() {
                    play.toggle_minimap();
                }
                ui.label(if play.gps { "Follows rover" } else if play.pin.is_some() { "Centred on pin" } else { "Centred on latest discovery" });
            });
        });
    });
}

fn scale_bar(painter: &egui::Painter, end: Pos2, length: f32, label: &str) {
    let start = end - V2::new(length, 0.0);
    painter.line_segment([start, end], Stroke::new(2.0_f32, INK));
    for p in [start, end] {
        painter.line_segment([p - V2::Y * 3.0, p + V2::Y * 3.0], Stroke::new(1.5_f32, INK));
    }
    painter.text(start - V2::X * 6.0, Align2::RIGHT_CENTER, label, mono(12.0), INK);
}

fn draw_chart(painter: &egui::Painter, play: &Play, texture: egui::TextureId, origin: Pos2, scale: f32, small: bool) {
    let bounds = Rect::from_min_size(origin, V2::new(WORLD_W, WORLD_D) * scale);
    painter.image(texture, bounds, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    let to_map = |p: Vec2| origin + V2::new(p.x * scale, p.y * scale);
    let world = &play.game.world;
    for road in &world.roads {
        let (colour, width) = match road.kind {
            Surface::Asphalt => (Color32::from_rgb(60, 56, 52), 2.4),
            Surface::Gravel => (Color32::from_rgb(120, 96, 66), 1.8_f32),
            _ => (Color32::from_rgb(150, 110, 70), 1.0),
        };
        let points: Vec<Pos2> = road.pts.iter().step_by(3).map(|p| to_map(Vec2::new(p.x, p.z))).collect();
        painter.add(egui::Shape::line(points, Stroke::new(width, colour)));
    }
    // The ferry's line across the Narrows, and the boat on it, once
    // the rover knows there is one.
    if let Some(deck) = world.deck.as_ref().filter(|_| {
        world.places.iter().enumerate().any(|(i, p)| (p.name == tango_core::island::WEST_SLIP || p.name == tango_core::island::EAST_SLIP) && (play.game.found[i].is_some() || play.game.heard[i]))
    }) {
        let (a, b) = (to_map(deck.west), to_map(deck.east));
        let dashes = 34;
        for k in 0..dashes {
            let (t0, t1) = (k as f32 / dashes as f32, (k as f32 + 0.55) / dashes as f32);
            painter.line_segment([a + (b - a) * t0, a + (b - a) * t1], Stroke::new(1.4_f32, INK.gamma_multiply(0.7)));
        }
        let boat = to_map(deck.centre());
        painter.rect_filled(Rect::from_center_size(boat, V2::new(11.0, 6.0)), 1.5, INK);
        painter.rect_filled(Rect::from_center_size(boat, V2::new(7.0, 3.0)), 1.0, PAPER);
        let ferry = play.game.ferry;
        let word = match ferry.berth {
            Some(_) => format!("Ferry, sails {}", tango_core::ferry::hhmm(ferry.next.1)),
            None => "Ferry".to_string(),
        };
        painter.text(boat + V2::new(0.0, -10.0), Align2::CENTER_BOTTOM, word, FontId::proportional(12.0), INK);
    }
    // Places the rover has been to are named. So, fainter, are the
    // ones a signpost has told it about.
    for (i, place) in world.places.iter().enumerate() {
        let target = place.name == JETTY && play.game.item_of(ItemKind::Battery).is_some_and(|i| play.game.aboard(i));
        let at = to_map(place.pos);
        let known = play.game.found[i].is_some() || target;
        if (!known && !play.game.heard[i]) || !painter.clip_rect().contains(at) {
            continue;
        }
        let ink = if known { INK } else { INK.gamma_multiply(0.85) };
        if known {
            painter.circle_filled(at, 4.0, INK);
            painter.circle_filled(at, 2.0, if target { AMBER } else { PAPER });
        } else {
            painter.circle_stroke(at, 4.0, Stroke::new(1.5_f32, ink));
        }
        let font = FontId::proportional(if known { 14.0 } else { 13.0 });
        let label = painter.layout_no_wrap(place.name.to_owned(), font, ink);
        let clip = painter.clip_rect();
        let left = at.x + label.size().x + 10.0 > clip.right();
        let x = if left { at.x - label.size().x - 8.0 } else { at.x + 8.0 };
        let y = (at.y - label.size().y * 0.5 - 2.0).clamp(clip.top(), (clip.bottom() - label.size().y).max(clip.top()));
        let pos = Pos2::new(x, y);
        if small {
            painter.rect_filled(Rect::from_min_size(pos, label.size()).expand2(V2::new(3.0, 0.0)), 2.0, PAPER.gamma_multiply(0.78));
        }
        painter.galley(pos, label, ink);
    }
    // Whoever is waiting for something the rover has aboard.
    for i in (0..play.game.items.len()).filter(|&i| play.game.aboard(i)) {
        if let Some(e) = play.game.addressed(i).filter(|e| !e.find) {
            let p = &play.game.people[e.who];
            let at = to_map(p.at());
            painter.circle_filled(at, 5.0, INK);
            painter.circle_filled(at, 3.0, AMBER);
            painter.text(at + V2::new(8.0, 10.0), Align2::LEFT_CENTER, format!("{}, for the {}", p.name, e.what), FontId::proportional(13.0), INK);
        }
    }
    if let Some(pin) = play.pin {
        let at = to_map(pin);
        painter.line_segment([at, at + V2::new(0.0, -16.0)], Stroke::new(2.0_f32, Color32::from_rgb(190, 40, 30)));
        painter.circle_filled(at + V2::new(0.0, -18.0), 5.0, Color32::from_rgb(190, 40, 30));
    }
    if play.gps {
        // The rover: an arrow pointing where its nose points.
        let rover = &play.game.rover;
        let at = to_map(Vec2::new(rover.pos.x, rover.pos.z));
        let h = rover.heading();
        let dir = V2::new(h.sin(), -h.cos());
        let side = V2::new(-dir.y, dir.x);
        painter.add(egui::Shape::convex_polygon(
            vec![at + dir * 11.0, at - dir * 7.0 + side * 7.0, at - dir * 3.0, at - dir * 7.0 - side * 7.0],
            Color32::from_rgb(20, 120, 116),
            Stroke::new(1.5_f32, PAPER),
        ));
    }
}

fn log_panel(ctx: &egui::Context, play: &Play) {
    egui::Area::new(egui::Id::new("log")).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        sheet().show(ui, |ui| {
            ui.set_width(620.0);
            ui.label(RichText::new("Logbook").font(FontId::proportional(26.0)).color(INK));
            ui.label(
                RichText::new(format!("{:.1} km on the clock", play.game.rover.odometer / 1000.0))
                    .font(FontId::proportional(13.0))
                    .color(INK.gamma_multiply(0.7)),
            );
            ui.add_space(10.0);
            let pack = play.game.item_of(ItemKind::Battery);
            let status = if play.game.jetty_powered() {
                "The Saltgrass Jetty charger has its battery. Park there to top up."
            } else if pack.is_some_and(|i| play.game.aboard(i)) {
                "The jetty's battery is aboard. Its cradle is beside the yellow post at the end of Saltgrass Jetty."
            } else {
                "The charger at Saltgrass Jetty is dead: its battery is lying loose somewhere. It was last seen in the depot yard."
            };
            ui.label(RichText::new(status).color(INK));
            ui.add_space(8.0);
            // The depot's list: who is waiting on what, and what came of it.
            let stamp = |t: f64| {
                let minute = (t.rem_euclid(86_400.0) / 60.0) as u32;
                format!("Day {}, {:02}:{:02}", (t / 86_400.0) as u32, minute / 60, minute % 60)
            };
            for e in play.game.errands.iter().filter(|e| e.known) {
                let p = &play.game.people[e.who];
                let mut what = e.what.trim_start_matches("an ").trim_start_matches("a ").to_string();
                what[..1].make_ascii_uppercase();
                let head = match (e.find, e.stage) {
                    // Whose it is stays a question until they take it.
                    (true, Stage::Done) => format!("{what}, home with {}", p.name),
                    (true, _) => format!("{what}, found at {}", e.place),
                    (false, Stage::Waiting) => format!("Parcel for {}, {}", p.name, e.place),
                    (false, _) => format!("{}, {}", p.name, e.place),
                };
                ui.label(RichText::new(head).font(FontId::proportional(17.0)).color(INK).strong());
                let when = match (e.stage, e.delivered, e.finished) {
                    (Stage::Done, _, Some(t)) if e.find => format!("Brought home {}", stamp(t)),
                    (Stage::Done, _, Some(t)) => format!("Finished {}", stamp(t)),
                    (Stage::Working, Some(t), _) => format!("Delivered {}", stamp(t)),
                    _ if e.find => match e.told {
                        // Somebody pointed: which way, as near as the chart can say.
                        Some((who, at)) => {
                            let places = &play.game.world.places;
                            let near = places.iter().min_by(|a, b| a.pos.distance(at).total_cmp(&b.pos.distance(at)));
                            format!("Whose is it? {} pointed towards {}.", play.game.people[who].name, near.map_or("the village", |p| p.name))
                        }
                        None => "Whose is it? Somebody may know: show it to them with the \"?\" on the screen (E).".to_string(),
                    },
                    _ => format!("Contents: {}", e.what),
                };
                ui.label(RichText::new(when).font(FontId::proportional(12.0)).color(INK.gamma_multiply(0.65)));
                ui.label(RichText::new(e.notes[e.stage as usize]).font(FontId::proportional(15.0)).color(INK));
                ui.add_space(8.0);
            }
            // Walls gone through, and what became of them.
            for hole in play.game.holes.iter().rev().take(4) {
                let what = tango_core::walls::name(&play.game, hole.ob);
                let mut what = what.trim_start_matches("the ").to_string();
                what[..1].make_ascii_uppercase();
                let (head, when) = match hole.fix {
                    tango_core::walls::Fix::Mended { t } => (format!("{what}, boarded over"), format!("Mended {}", stamp(t))),
                    _ => (format!("{what}, a hole in the boards"), format!("Since {}", stamp(hole.t))),
                };
                ui.label(RichText::new(head).font(FontId::proportional(17.0)).color(INK).strong());
                ui.label(RichText::new(when).font(FontId::proportional(12.0)).color(INK.gamma_multiply(0.65)));
                let mut lines = Vec::new();
                if hole.open() {
                    tango_core::walls::keeper_lines(&play.game, hole, &mut lines);
                } else {
                    let by = hole.keeper.map_or("Somebody", |k| play.game.people[k].name);
                    lines.push(if hole.brought { format!("You brought the boards and {by} nailed them up.") } else { format!("{by} fetched the boards and nailed them up.") });
                }
                ui.label(RichText::new(lines.join(" ")).font(FontId::proportional(15.0)).color(INK));
                ui.add_space(8.0);
            }
            if let Some(bot) = play.game.bot.as_ref().filter(|b| b.met) {
                use tango_core::bot::Leg;
                ui.label(RichText::new(format!("{}, on the depot round", tango_core::bot::NAME)).font(FontId::proportional(17.0)).color(INK).strong());
                let now = match bot.leg {
                    _ if bot.rover.flooded => "It is in the water somewhere, waiting to be fetched.",
                    _ if bot.rover.tipped() => "It is lying on its side, waiting for somebody to set it up.",
                    Leg::Depot => "In its bay in the depot yard.",
                    Leg::Up => "On its way up the Saddle Road.",
                    Leg::Mast => "Stopped at the relay on Windy Saddle.",
                    Leg::Down => "On its way home down the Saddle Road.",
                };
                ui.label(RichText::new(now).font(FontId::proportional(12.0)).color(INK.gamma_multiply(0.65)));
                ui.label(
                    RichText::new("It keeps a round of its own. Every day after noon Maro sets Renn's dinner on its rack and it takes the tin up to the relay by road, then brings yesterday's empty home. A tin under a red cloth has dinner in it.")
                        .font(FontId::proportional(15.0))
                        .color(INK),
                );
                ui.add_space(8.0);
            }
            if let Some(flock) = play.game.flock.as_ref().filter(|f| f.met) {
                ui.label(RichText::new("Sorrel's flock, at Ramsfold").font(FontId::proportional(17.0)).color(INK).strong());
                let (count, penned, astray) = (flock.sheep.len(), flock.penned(), flock.astray());
                let now = match (penned, astray) {
                    (p, 0) if p == count => "All in the pen.".to_string(),
                    (0, 0) => "Out on the walk behind the pen.".to_string(),
                    (_, 0) => "On their way between the pen and the walk.".to_string(),
                    (_, 1) => "One of them is off on her own somewhere.".to_string(),
                    (_, n) => format!("{n} of them are off on their own somewhere."),
                };
                ui.label(RichText::new(now).font(FontId::proportional(12.0)).color(INK.gamma_multiply(0.65)));
                let mut note = "Eight ewes and two lambs, each with a smudge of Sorrel's red on the rump. She takes them up to the walk in the morning and fetches them down before dark. They keep clear of anything on wheels that is moving, and stay close to each other when they are worried.".to_string();
                if flock.followed {
                    note.push_str(" The dark one with the bell is not worried by wheels at all: go slowly and she comes along behind. She takes herself home at dusk.");
                }
                ui.label(RichText::new(note).font(FontId::proportional(15.0)).color(INK));
                ui.add_space(8.0);
            }
            let met: Vec<String> = play.game.people.iter().filter(|p| p.met).map(|p| format!("{}, who {}", p.name, p.role)).collect();
            if !met.is_empty() {
                ui.label(RichText::new(format!("Met so far: {}.", met.join("; "))).font(FontId::proportional(14.0)).color(INK.gamma_multiply(0.8)));
                ui.add_space(8.0);
            }
            let mut entries: Vec<(f64, usize)> = play.game.found.iter().enumerate().filter_map(|(i, t)| t.map(|t| (t, i))).collect();
            entries.sort_by(|a, b| b.0.total_cmp(&a.0));
            if entries.is_empty() {
                ui.label(RichText::new("Nothing written yet. Go and look.").font(FontId::proportional(16.0)).color(INK));
            }
            for (t, i) in entries {
                let place = &play.game.world.places[i];
                let minute = ((t.rem_euclid(86_400.0)) / 60.0) as u32;
                ui.label(RichText::new(place.name).font(FontId::proportional(19.0)).color(INK).strong());
                ui.label(
                    RichText::new(format!("Day {}, {:02}:{:02}", (t / 86_400.0) as u32, minute / 60, minute % 60))
                        .font(FontId::proportional(12.0))
                        .color(INK.gamma_multiply(0.65)),
                );
                ui.label(RichText::new(place.note).font(FontId::proportional(15.0)).color(INK));
                ui.add_space(12.0);
            }
        });
    });
}

fn menu_panel(ctx: &egui::Context, play: &mut Play) {
    egui::Area::new(egui::Id::new("menu")).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        case().show(ui, |ui| {
            ui.set_width(430.0);
            ui.label(RichText::new("ISLE OF TANGO").font(mono(24.0)).color(GLOW));
            ui.label(RichText::new("paused").font(mono(13.0)).color(DIM));
            ui.add_space(10.0);
            for (keys, what) in [
                ("W A S D / arrows", "drive"),
                ("SPACE", "handbrake"),
                ("Y", "drive / crawl / boost"),
                ("B", "tyres: road / soft ground"),
                ("mouse", "swing and lift the arm"),
                ("Q", "pointer assist / manual crane"),
                ("R / F", "boom out / in"),
                ("Z / X", "turn claw left / right"),
                ("click / right click", "close / open the claw"),
                ("E / G", "screen dial: hello, thanks, ?"),
                ("T (hold)", "right the rover"),
                ("BACKSPACE (hold)", "call for recovery"),
                ("V / C", "mounted / free camera"),
                ("J", "mounted camera damping"),
                ("K", "wipe mounted camera"),
                ("ALT + mouse, wheel", "look around, zoom"),
                ("N", "Tango TV: watch the island"),
                ("M / L", "map / logbook    Shift+M mini map"),
                ("P", "pause"),
                ("F6 / F9", "save / load"),
            ] {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{keys:<20}")).font(mono(14.0)).color(GLOW));
                    ui.label(RichText::new(what).font(mono(14.0)).color(DIM));
                });
            }
            ui.add_space(12.0);
            let button = |ui: &mut egui::Ui, text: &str| ui.add(egui::Button::new(RichText::new(text).font(mono(15.0)).color(CASE)).fill(GLOW)).clicked();
            ui.horizontal(|ui| {
                if button(ui, "RESUME") {
                    play.panel = Panel::None;
                    play.paused = false;
                }
                if button(ui, "SAVE") {
                    play.save();
                }
                if button(ui, "LOAD") {
                    play.load();
                }
                if button(ui, "SAVE & QUIT") {
                    play.quit = true;
                }
            });
        });
    });
}

fn visibility_text(metres: f32) -> String {
    if metres >= 950.0 { format!("{:.0} km", metres / 1000.0) } else { format!("{:.0} m", (metres / 50.0).round() * 50.0) }
}

fn glass(ctx: &egui::Context, rover: &tango_core::rover::Rover) {
    let glass = &rover.glass;
    let rect = ctx.content_rect();
    let pivot = rect.center_bottom();
    let paint = ctx.layer_painter(egui::LayerId::background());
    let scale = rect.height();
    for spot in &glass.spots {
        let centre = pivot + V2::new(spot.x * rect.width(), -spot.y * scale);
        let r = spot.radius * scale;
        if spot.rain {
            // A clear bead: a pale rim, a dark lower lip and a glint.
            paint.circle_filled(centre, r, Color32::from_rgba_unmultiplied(205, 220, 228, 40));
            paint.circle_stroke(centre, r, Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(225, 236, 242, 52)));
            paint.circle_filled(centre + V2::new(0.0, 0.3) * r, r * 0.62, Color32::from_rgba_unmultiplied(24, 34, 42, 42));
            paint.circle_filled(centre - V2::new(0.3, 0.38) * r, r * 0.2, Color32::from_white_alpha(150));
            continue;
        }
        let [red, green, blue] = if spot.snow { [222, 237, 242] } else { [66, 42, 29] };
        // Soft defocused fringes, a trailing bead and flecks around the impact.
        let seed = (spot.x * 71.0 + spot.y * 13.0).abs();
        let mut mesh = egui::Mesh::default();
        let pigment = Color32::from_rgba_unmultiplied(red, green, blue, 196);
        let mut bead = |at: Pos2, radius: f32| {
            let base = mesh.vertices.len() as u32;
            mesh.colored_vertex(at, pigment);
            for i in 0..20 {
                let angle = i as f32 * std::f32::consts::TAU / 20.0;
                let edge = radius * (1.25 + 0.18 * (3.0 * angle + seed).sin());
                mesh.colored_vertex(at + V2::angled(angle) * edge, Color32::TRANSPARENT);
                mesh.add_triangle(base, base + 1 + i, base + 1 + (i + 1) % 20);
            }
        };
        bead(centre, r);
        for i in 0..5 {
            let phase = seed * (i + 1) as f32;
            let offset = V2::angled(phase) * r;
            let size = 0.12 + 0.64 * (i as f32 / 4.0).powi(2);
            bead(centre + offset * (1.48 - size + 0.27 * phase.sin()), r * size);
        }
        paint.add(mesh);
        paint.circle_filled(centre - V2::new(0.12, 0.43) * r, r * 0.1, Color32::from_white_alpha(40));
    }
    if let Some(angle) = glass.angle() {
        let axis = V2::new(rect.width() * angle.cos(), -scale * angle.sin());
        let span = [pivot, pivot + axis * 1.2];
        paint.line_segment(span, Stroke::new(scale * 0.034, Color32::from_black_alpha(90)));
        paint.line_segment(span, Stroke::new(scale * 0.022, CASE));
        paint.line_segment(span, Stroke::new(scale * 0.009, Color32::from_rgb(60, 67, 64)));
        paint.circle_filled(pivot + axis * 0.31, scale * 0.019, CASE);
    } else if !glass.spots.is_empty() && rover.battery_wh > 0.0 && !rover.flooded {
        let at = rect.center_top() + V2::new(0., 15.);
        paint.rect_filled(Rect::from_center_size(at, V2::new(92., 24.)), 4., CASE);
        paint.text(at, Align2::CENTER_CENTER, "K  WIPE", mono(15.), GLOW);
    }
}
