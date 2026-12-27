use super::*;
use bevy::camera::primitives::Aabb;
use crate::cladding::CladMaterial;
use std::collections::HashMap;

pub trait Screen: bevy::pbr::Material + Clone {
    fn paint(&mut self) -> &mut StandardMaterial;
}

impl Screen for StandardMaterial {
    fn paint(&mut self) -> &mut StandardMaterial { self }
}

impl Screen for CladMaterial {
    fn paint(&mut self) -> &mut StandardMaterial { &mut self.base }
}

pub struct Veil<M: Screen> {
    original: Handle<M>,
    thin: Handle<M>,
    clear: f32,
}

/// Check the silhouette as well as the centre. End each ray just short
/// of the bot so a wall in front of its bumper stays solid.
fn blocks(eye: Vec3, bot: Vec3, pose: &GlobalTransform, bounds: &Aabb, mesh: &Mesh) -> bool {
    let hub = bot + Vec3::Y * 0.64;
    let across = (hub - eye).cross(Vec3::Y).normalize_or_zero() * 0.44;
    [Vec3::ZERO, across, -across, Vec3::Y * 0.46, Vec3::NEG_Y * 0.36].into_iter().any(|offset| {
        let Ok((dir, length)) = Dir3::new_and_length(hub + offset - eye) else { return false };
        crate::scene_pick::mesh_distance(Ray3d::new(eye, dir), pose, bounds, Some(mesh))
            .is_some_and(|t| t < length - 0.12)
    })
}

/// Swap only the obstructing instance, never edit a shared paint. Keep
/// the same translucent copy through brief gaps between slats.
#[allow(clippy::type_complexity)]
pub fn sight<M: Screen>(
    v: Res<crate::View>,
    time: Res<Time>,
    camera: Single<&GlobalTransform, With<scene::MainCam>>,
    assets: Option<Res<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<M>>>,
    mut faded: Local<HashMap<Entity, Veil<M>>>,
    mut meshes: Query<
        (Entity, &GlobalTransform, &Aabb, &InheritedVisibility, &Mesh3d, &mut MeshMaterial3d<M>),
        (Without<Part>, Without<terrain::Ground>, Without<scene::Base>, Without<bevy::mesh::skinning::SkinnedMesh>),
    >,
) {
    let r = &v.rover;
    let eye = camera.translation();
    let chase = (r.active || r.rehearsed()) && r.cam.live && !r.directing() &&
        (!r.cockpit || r.assisting()) && eye.distance_squared(r.pos) < 121.;
    let (Some(assets), Some(mut materials)) = (assets, materials) else { return };
    let dt = time.delta_secs();
    if chase {
        let middle = (eye + r.pos) * 0.5;
        let radius = eye.distance(r.pos) * 0.5 + 1.2;
        for (id, pose, bounds, shown, mesh, mut paint) in &mut meshes {
            if !shown.get() { continue; }
            let centre = pose.transform_point(bounds.center.into());
            let extent = pose.affine().matrix3.abs() * bounds.half_extents;
            if centre.y + extent.y < r.pos.y + 0.18 || centre.distance_squared(middle) > (radius + extent.length()).powi(2)
                || extent.max_element() > 60. { continue; }
            let Some(mesh) = assets.get(&mesh.0) else { continue };
            if !blocks(eye, r.pos, pose, bounds, mesh) { continue; }
            if let Some(veil) = faded.get_mut(&id) {
                if paint.0 == veil.thin || paint.0 == veil.original {
                    if paint.0 != veil.thin {
                        paint.0 = veil.thin.clone();
                    }
                    if veil.clear > 0.06 {
                        if let Some(copy) = materials.get_mut(&veil.thin) {
                            copy.paint().base_color.set_alpha(0.12);
                        }
                    }
                    veil.clear = 0.;
                    continue;
                }
            }
            let Some(mut copy) = materials.get(&paint.0).cloned() else { continue };
            let base = copy.paint();
            base.alpha_mode = AlphaMode::Blend;
            base.base_color.set_alpha(0.12);
            let thin = materials.add(copy);
            let original = std::mem::replace(&mut paint.0, thin.clone());
            faded.insert(id, Veil { original, thin, clear: 0. });
        }
    }
    faded.retain(|id, veil| {
        let Ok((_, _, _, _, _, mut paint)) = meshes.get_mut(*id) else { return false };
        if paint.0 != veil.thin { return false; }
        if !chase || veil.clear >= 0.24 {
            paint.0 = veil.original.clone();
            return false;
        }
        if veil.clear > 0.06 {
            if let Some(copy) = materials.get_mut(&veil.thin) {
                copy.paint().base_color.set_alpha(0.12 + 0.88 * ((veil.clear - 0.06) / 0.18).clamp(0., 1.));
            }
        }
        veil.clear += dt.min(0.05);
        true
    });
}

#[test]
fn passing_a_wall_only_fades_the_near_instance() {
    let mut app = App::new();
    let mut v = crate::View::default();
    v.rover.active = true;
    v.rover.cam.live = true;
    let mut time = Time::<()>::default();
    time.advance_by(std::time::Duration::from_millis(40));
    app.insert_resource(v).insert_resource(time)
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_systems(Update, sight::<StandardMaterial>);
    let world = app.world_mut();
    let eye = GlobalTransform::from_xyz(0., UP, BACK);
    world.spawn((scene::MainCam, eye));
    let shape = world.resource_mut::<Assets<Mesh>>().add(Cuboid::new(2., 2., 0.1));
    let original = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
    let [near, far] = [1.5, -1.5].map(|z| world.spawn((
        GlobalTransform::from_xyz(0., 1., z),
        Aabb::from_min_max(Vec3::new(-1., -1., -0.05), Vec3::new(1., 1., 0.05)),
        InheritedVisibility::VISIBLE,
        Mesh3d(shape.clone()),
        MeshMaterial3d(original.clone()),
    )).id());
    let paint = |app: &App, id| app.world().get::<MeshMaterial3d<StandardMaterial>>(id).unwrap().0.clone();
    app.update();
    assert_eq!(paint(&app, far), original);
    let thin = paint(&app, near);
    assert_ne!(thin, original);
    app.update();
    assert_eq!(paint(&app, near), thin);
    let move_wall = |app: &mut App, x| *app.world_mut().get_mut::<GlobalTransform>(near).unwrap() = GlobalTransform::from_xyz(x, 1., 1.5);
    move_wall(&mut app, 3.);
    for _ in 0..9 { app.update(); }
    assert_eq!(paint(&app, near), original);
    move_wall(&mut app, 0.);
    app.update();
    assert_ne!(paint(&app, near), original);
    app.world_mut().resource_mut::<crate::View>().rover.active = false;
    app.update();
    assert_eq!(paint(&app, near), original);
}
