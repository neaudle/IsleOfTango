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
use crate::console::Keys as _;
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
) -> Option<(usize, f32)> {
    intersections(d, ray, show_upper, roofs, open, false)
        .min_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.2.total_cmp(&b.2)))
        .map(|(id, distance, _)| (id, distance))
}

fn intersections(
    d: &Content,
    ray: Ray3d,
    show_upper: bool,
    roofs: bool,
    open: Option<usize>,
    buildings_only: bool,
) -> impl Iterator<Item = (usize, f32, f32)> {
    d.rooms
        .iter()
        .enumerate()
        .filter_map(move |(j, r)| {
            if (!show_upper && r.z > 0.) || (buildings_only && r.outdoor) {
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
            if buildings_only && !enclosed {
                return None;
            }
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
}

pub const FLIGHT_RANGE: f32 = 80.;

/// Free flight has no fixed focal distance. Test the segment to the subject,
/// sharing the picker's rotated walls, roof slopes and cutaway exemptions.
pub fn in_sight(
    feed: &Feed,
    view: &View,
    open: Option<usize>,
    eye: Vec3,
    target: Vec3,
) -> bool {
    let delta = target - eye;
    let Ok(direction) = Dir3::new(delta) else { return false };
    let distance = delta.length();
    if distance > FLIGHT_RANGE {
        return false;
    }
    let ray = Ray3d::new(eye, direction);
    if intersections(&feed.data, ray, view.show_upper, view.roofs, open, true)
        .any(|(_, hit, _)| hit < distance - 0.1)
    {
        return false;
    }
    clear_ground(feed, eye, target)
}

pub fn clear_ground(feed: &Feed, eye: Vec3, target: Vec3) -> bool {
    let delta = target - eye;
    let steps = (delta.xz().length() / 2.).ceil() as usize;
    (1..steps).all(|step| {
        let p = eye.lerp(target, step as f32 / steps as f32);
        p.y >= crate::terrain::surface(&feed.ground, p.x as f64, p.z as f64) as f32
    })
}

use bevy::camera::primitives::Aabb;
use crate::scene::{Base, Figure, Part};

// Two-sided Möller–Trumbore. Cutaways can be viewed from either side.
pub(crate) fn triangle(ray: Ray3d, [a, b, c]: [Vec3; 3]) -> Option<f32> {
    let ab = b - a;
    let ac = c - a;
    let p = ray.direction.cross(ac);
    let det = ab.dot(p);
    if det.abs() < 1e-9 {
        return None;
    }
    let from_a = ray.origin - a;
    let u = from_a.dot(p) / det;
    if !(0. ..=1.).contains(&u) {
        return None;
    }
    let q = from_a.cross(ab);
    let v = ray.direction.dot(q) / det;
    let t = ac.dot(q) / det;
    (v >= 0. && u + v <= 1. && t >= 0.).then_some(t)
}

/// Measure in world metres even for non-uniformly scaled limbs and rotated walls.
pub(crate) fn mesh_distance(ray: Ray3d, pose: &GlobalTransform, bounds: &Aabb, mesh: Option<&Mesh>) -> Option<f32> {
    let inverse = pose.affine().inverse();
    let origin = inverse.transform_point3(ray.origin);
    let direction = inverse.transform_vector3(*ray.direction);
    let (unit, scale) = Dir3::new_and_length(direction).ok()?;
    let relative = Ray3d::new(origin - Vec3::from(bounds.center), unit);
    let entry = slab(relative, bounds.half_extents.into())?;
    // A batched wall includes both jambs. Its bounds alone would fill the doorway.
    let Some(faces) = mesh.and_then(|m| m.triangles().ok()) else {
        return Some(entry / scale);
    };
    let local_ray = Ray3d::new(origin, unit);
    faces.filter_map(|face| triangle(local_ray, face.vertices))
        .min_by(f32::total_cmp).map(|t| t / scale)
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct Geometry<'w, 's> {
    roots: Query<'w, 's, (Entity, &'static Figure, &'static GlobalTransform, &'static InheritedVisibility)>,
    children: Query<'w, 's, &'static Children>,
    assets: Option<Res<'w, Assets<Mesh>>>,
    meshes: Query<'w, 's, (
        &'static GlobalTransform,
        &'static Aabb,
        &'static InheritedVisibility,
        &'static Mesh3d,
        Has<bevy::mesh::skinning::SkinnedMesh>,
    ), Without<Base>>,
    shell: Query<'w, 's, Entity, (With<Part>, With<Mesh3d>)>,
    fixtures: Query<'w, 's, (Entity, &'static GlobalTransform), (With<Part>, With<SceneRoot>)>,
    cabinets: Option<Res<'w, crate::power::Cabinets>>,
}

#[derive(Default)]
pub struct Hits {
    pub people: Vec<(f32, usize)>,
    pub cabinet: Option<usize>,
    pub generator: bool,
    pub limit: f32,
}

impl Geometry<'_, '_> {
    pub fn probe(&self, feed: &Feed, ray: Ray3d, flying: bool, equipment: bool) -> Hits {
        let distance = |entity| {
            let (pose, bounds, visible, handle, skinned) = self.meshes.get(entity).ok()?;
            if !visible.get() {
                return None;
            }
            // Reject distant pieces before inverting their transforms or
            // looking up their triangle data. Include off-centre mesh origins.
            let affine = pose.affine();
            let center = affine.transform_point3a(bounds.center);
            let extent = affine.matrix3.abs() * bounds.half_extents;
            let delta = Vec3::from(center) - ray.origin;
            if delta.cross(*ray.direction).length_squared() > extent.length_squared() {
                return None;
            }
            // Skinned vertex data is in the bind pose. Use the animated bounds.
            let mesh = if skinned { None } else { self.assets.as_ref().and_then(|a| a.get(handle)) };
            mesh_distance(ray, pose, bounds, mesh)
        };
        // Use only room meshes still drawn after the cutaway. A
        // building's solid selection volume would swallow its own occupants.
        let mut limit = if flying { FLIGHT_RANGE } else { f32::INFINITY };
        for entity in &self.shell {
            if let Some(t) = distance(entity) {
                limit = limit.min(t);
            }
        }
        // Imported doors and furniture carry Part on the scene root.
        for (root, pose) in &self.fixtures {
            if (pose.translation() - ray.origin).cross(*ray.direction).length_squared() < 30. * 30. {
                for t in self.children.iter_descendants(root).filter_map(distance) {
                    limit = limit.min(t);
                }
            }
        }
        let clear = |t: f32| !flying || clear_ground(feed, ray.origin, ray.get_point(t));
        let mut hits = Hits::default();
        if equipment {
            if let Some((room, t)) = self.cabinets.as_ref().and_then(|c| c.pick(ray))
                && t < limit && clear(t)
            {
                hits.cabinet = Some(room);
                limit = t;
            }
            if let Some(t) = crate::power::housing_distance(feed, ray)
                && t < limit && clear(t)
            {
                hits.generator = true;
                hits.cabinet = None;
                limit = t;
            }
        }
        hits.limit = limit;
        for (root, figure, pose, visible) in &self.roots {
            // Skip distant hierarchies before visiting individual fingers,
            // clothing and props. Leave room for the largest Icon's wings.
            let offset = pose.translation() - ray.origin;
            if !visible.get() || offset.cross(*ray.direction).length_squared() > 30. * 30. {
                continue;
            }
            if let Some(t) = self.children.iter_descendants(root)
                .filter_map(distance).min_by(f32::total_cmp)
                && t < limit && clear(t)
            {
                hits.people.push((t, figure.0));
            }
        }
        hits.people.sort_by(|a, b| a.0.total_cmp(&b.0));
        hits
    }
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
    fn wall_bounds_do_not_close_a_doorway() {
        let mut wall = crate::infra::Soup::default();
        for x in [-2., 2.] {
            wall.boxed(Vec3::X * x, Vec3::new(1., 2., 0.1), Quat::IDENTITY, [1.; 4]);
        }
        let mesh = wall.mesh();
        let bounds = Aabb::from_min_max(Vec3::new(-3., -2., -0.1), Vec3::new(3., 2., 0.1));
        let hit = |x| mesh_distance(
            Ray3d::new(Vec3::new(x, 0., 5.), Dir3::NEG_Z),
            &GlobalTransform::IDENTITY, &bounds, Some(&mesh),
        );
        assert!(hit(0.).is_none());
        for x in [-2., 2.] {
            assert!((hit(x).unwrap() - 4.9).abs() < 0.001);
        }
    }

    #[test]
    fn cutaway_exposes_nearest_visible_limb_and_ignores_activity_rings() {
        use bevy::ecs::system::SystemState;
        let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::ISLAND), 0);
        let mut world = World::new();
        let bounds = Aabb::from_min_max(Vec3::splat(-0.5), Vec3::splat(0.5));
        let visible = InheritedVisibility::VISIBLE;
        // A ray through the far end of two overlapping horizontal bodies.
        let ray = Ray3d::new(Vec3::new(0.85, 0., 10.), Dir3::NEG_Z);
        for (id, z) in [(0, 0.), (1, 3.)] {
            let root = world.spawn((Figure(id), GlobalTransform::from_xyz(0., 0., z), visible)).id();
            let limb = Transform::from_xyz(0., 0., z)
                .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
                .with_scale(Vec3::new(0.35, 2., 0.5));
            world.spawn((ChildOf(root), Mesh3d::default(), bounds, GlobalTransform::from(limb), visible));
            world.spawn((ChildOf(root), Base(id), Mesh3d::default(), bounds, GlobalTransform::from_xyz(0.85, 0., 6.), visible));
        }
        let wall = world.spawn((
            Part { room: 0, wall: true, roof: false },
            Mesh3d::default(), bounds, GlobalTransform::from_xyz(0.85, 0., 5.), visible,
        )).id();
        let mut state = SystemState::<Geometry>::new(&mut world);
        let mut probe = |world: &World| state.get(world).probe(&feed, ray, false, false).people;
        assert!(probe(&world).is_empty());
        world.entity_mut(wall).insert(InheritedVisibility::HIDDEN);
        let people = probe(&world);
        assert_eq!(people.len(), 2);
        assert_eq!((people[0].1, people[1].1), (1, 0));
        assert!((people[0].0 - 6.75).abs() < 0.001);
    }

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
    fn flight_labels_respect_range_terrain_and_cutaways() {
        let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::ISLAND), 0);
        let view = View::default();
        let cottage = feed.data.rooms.iter().position(|r| r.key == "light-cottage").unwrap();
        let inside = center(&feed.data.rooms[cottage]) + Vec3::Y;
        let eye = inside + Vec3::Y * 20.;
        assert!(!in_sight(&feed, &view, None, eye, inside));
        assert!(in_sight(&feed, &view, Some(cottage), eye, inside));
        assert!(in_sight(&feed, &view, None, eye, eye + Vec3::Y * 79.));
        assert!(!in_sight(&feed, &view, None, eye, eye + Vec3::Y * 81.));
        let below = inside - Vec3::Y * 20.;
        assert!(!clear_ground(&feed, eye, below + Vec3::X * 16.));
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
                                    if ui.key(&d.people[i].name).clicked() {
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
                                if ui.key(text).clicked() {
                                    fridge = Some(j);
                                }
                            }
                            if self.generator && ui.key("Inspect generator").clicked() {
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
                                if ui.key(format!("{verb} · {}", r.name)).clicked() {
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
