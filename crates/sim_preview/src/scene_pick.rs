//! Scene selection uses the same room axes and roof slopes as scene::setup.
use crate::{
    exterior::Role,
    interior, roof_cutaway,
    scene::{center, facing},
};
use bevy::{
    math::bounding::{Aabb3d, RayCast3d},
    prelude::*,
};
use bevy_egui::egui::Pos2;
use sim_core::Content;

fn local(ray: Ray3d, origin: Vec3, rotation: Quat) -> Ray3d {
    let inverse = rotation.inverse();
    Ray3d::new(inverse * (ray.origin - origin), inverse * ray.direction)
}

fn slab(ray: Ray3d, half: Vec3) -> Option<f32> {
    RayCast3d::from_ray(ray, f32::MAX).aabb_intersection_at(&Aabb3d::new(Vec3::ZERO, half))
}

fn roof(ray: Ray3d, w: f32, depth: f32, h: f32, pitch: f32) -> Option<f32> {
    let ridge = Vec3::Y * (h + depth * 0.5 * pitch.tan() + 0.13);
    let slope = (depth * 0.5 + 0.48) / pitch.cos();
    [-1., 1.]
        .into_iter()
        .filter_map(|side| {
            let tilt = Quat::from_rotation_x(side * pitch);
            let mid = ridge + tilt * Vec3::Z * (side * slope * 0.5);
            slab(
                local(ray, mid, tilt),
                Vec3::new(w * 0.5 + 0.44, 0.16, slope * 0.5),
            )
        })
        .min_by(f32::total_cmp)
}

pub fn room(
    d: &Content,
    ray: Ray3d,
    show_upper: bool,
    roofs: bool,
    open: Option<usize>,
) -> Option<usize> {
    d.rooms
        .iter()
        .enumerate()
        .filter_map(|(j, r)| {
            if !show_upper && r.z > 0. {
                return None;
            }
            let ray = local(ray, center(r), facing(d, j));
            let w = r.width as f32;
            let depth = r.depth as f32;
            // Cheap reject before looking up architecture for the whole island.
            slab(ray, Vec3::new(w * 0.5 + 1., 100., depth * 0.5 + 1.))?;
            let enclosed = !r.outdoor
                && r.building != "outside"
                && !interior::open_station(d, j)
                && !roof_cutaway::same_building(d, open, j);
            let h = if enclosed {
                interior::wall_height(d, j)
            } else {
                0.18
            };
            let half = Vec3::new(w, h, depth) * 0.5;
            let body = slab(
                Ray3d::new(ray.origin - Vec3::Y * half.y, ray.direction),
                half,
            );
            let top = if roofs && enclosed && !d.rooms.iter().any(|o| o.parent == j && o.z > r.z) {
                roof(ray, w, depth, h, Role::of(d, j).pitch(r))
            } else {
                None
            };
            let distance = body.into_iter().chain(top).min_by(f32::total_cmp)?;
            Some((j, distance, w * depth))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.2.total_cmp(&b.2)))
        .map(|x| x.0)
}

// A narrow capsule follows the projected body from shoes to head. At
// map scale keep a small click allowance around the entire silhouette.
pub fn body(at: Pos2, foot: Pos2, head: Pos2, radius: f32) -> f32 {
    let axis = head - foot;
    let t = ((at - foot).dot(axis) / axis.length_sq().max(0.001)).clamp(0., 1.);
    at.distance(foot + axis * t) / radius.max(10.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choosing_a_name_inspects_the_resident_over_the_room() {
        let feed = Feed::from_sim(1, sim_core::Sim::new(1, sim_core::ISLAND), 0);
        let mut v = View::default();
        let mut watch = Watch::default();
        let menu = Choices {
            at: Pos2::new(100., 100.),
            people: vec![(0., 1), (0.2, 0)],
            room: Some(feed.view.poses[1].room),
            cabinet: None,
            generator: false,
        };
        let ctx = egui::Context::default();
        let pos = menu.at + egui::vec2(20., 15.);
        let mut open = true;
        for pressed in [None, None, Some(true), Some(false)] {
            assert!(open);
            let mut input = egui::RawInput::default();
            input.events.push(egui::Event::PointerMoved(pos));
            if let Some(pressed) = pressed {
                input.events.push(egui::Event::PointerButton {
                    pos,
                    pressed,
                    button: egui::PointerButton::Primary,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let _ = ctx.run(input, |ctx| {
                open = menu.show(ctx, &mut v, &feed, &mut watch)
            });
        }
        assert!(!open);
        assert_eq!(v.peek, Some(Target::Resident(1)));
    }

    #[test]
    fn roof_ridge_and_rotated_footprint() {
        let ray = Ray3d::new(Vec3::new(0., 20., 0.), Dir3::NEG_Y);
        assert!(roof(ray, 10., 8., 4., 0.4).unwrap() < 15.);
        let corner = Ray3d::new(Vec3::new(4., 20., 4.), Dir3::NEG_Y);
        let rotated = local(
            corner,
            Vec3::ZERO,
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_4),
        );
        assert!(slab(rotated, Vec3::splat(4.)).is_none());
    }

    #[test]
    fn head_feet_and_top_down() {
        let foot = Pos2::new(0., 100.);
        let head = Pos2::ZERO;
        for p in [head, foot, Pos2::new(12., 50.)] {
            assert!(body(p, foot, head, 16.) < 1.);
        }
        assert!(body(foot, foot, foot, 0.) < 1.);
        assert!(body(Pos2::new(20., 40.), foot, head, 16.) > 1.);
    }
}

use crate::{
    Feed, View,
    finder::Target,
    navigation::{self, Destination, Source},
    observer::Watch,
};
use bevy_egui::egui;

/// Keep the original targets while the simulation and camera carry on.
pub struct Choices {
    pub at: Pos2,
    pub people: Vec<(f32, usize)>,
    pub room: Option<usize>,
    pub cabinet: Option<usize>,
    pub generator: bool,
}

impl Choices {
    pub fn show(&self, ctx: &egui::Context, v: &mut View, feed: &Feed, watch: &mut Watch) -> bool {
        if v.menu.is_some() || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            return false;
        }
        let mut destination = None;
        let mut fridge = None;
        let menu = egui::Area::new(egui::Id::new("scene_choices"))
            .order(egui::Order::Foreground)
            .fixed_pos(self.at)
            .constrain_to(ctx.available_rect())
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    let d = &feed.data;
                    egui::ScrollArea::vertical()
                        .max_height(280.)
                        .show(ui, |ui| {
                            for &(_, i) in &self.people {
                                ui.horizontal(|ui| {
                                    if ui.button(&d.people[i].name).clicked() {
                                        destination =
                                            Some(Destination::Inspect(Target::Resident(i)));
                                    }
                                    if ui.small_button("Follow").clicked() {
                                        destination = Some(Destination::Follow(i, None));
                                    }
                                });
                            }
                            if let Some(j) = self.cabinet {
                                let text = if d.rooms[j].key == sim_core::power::CAFE {
                                    "Inspect cold store"
                                } else {
                                    "Inspect fridge"
                                };
                                if ui.button(text).clicked() {
                                    fridge = Some(j);
                                }
                            }
                            if self.generator && ui.button("Inspect generator").clicked() {
                                destination = Some(Destination::Inspect(
                                    crate::spirit::Subject::Generator.inspector(feed),
                                ));
                            }
                            if let Some(j) = self.room {
                                if !self.people.is_empty() {
                                    ui.separator();
                                }
                                let r = &d.rooms[j];
                                let verb = if r.outdoor { "Inspect" } else { "Look inside" };
                                if ui.button(format!("{verb} · {}", r.name)).clicked() {
                                    destination = Some(Destination::Inspect(Target::Place(j)));
                                }
                            }
                        });
                });
            });
        if let Some(target) = destination {
            navigation::go(v, feed, watch, target, Source::Scene);
        } else if let Some(room) = fridge {
            navigation::change_camera(v, |v| v.fridge = Some(room));
        } else {
            return !menu.response.clicked_elsewhere();
        }
        false
    }
}
