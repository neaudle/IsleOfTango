// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Amber dots anticipate the outbound stroke. Mint shows what letting go
//! now would do. Draw in the scene so a wall can hide the far end.
use crate::{Play, Stage, scene::srgb};
use bevy::{light::NotShadowCaster, prelude::*};

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, show.in_set(Stage::Show));
}

#[derive(Component)]
enum Mark { Dot(usize), Ring, Countdown }

#[derive(Resource)]
struct Colours([Handle<StandardMaterial>; 2]);

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let colours = [0xffbb49, 0x70ffcf].map(|hex| materials.add(StandardMaterial {
        base_color: srgb(hex), unlit: true, ..default()
    }));
    let bead = meshes.add(Sphere::new(1.).mesh().ico(1).unwrap());
    let ring = meshes.add(Torus::new(0.80, 1.));
    for mark in (0..40).map(Mark::Dot).chain([Mark::Ring, Mark::Countdown]) {
        let mesh = if matches!(mark, Mark::Dot(_)) { &bead } else { &ring };
        commands.spawn((mark, Mesh3d(mesh.clone()), MeshMaterial3d(colours[0].clone()), Transform::default(), Visibility::Hidden, NotShadowCaster));
    }
    commands.insert_resource(Colours(colours));
}

fn guide(play: &Play) -> Option<tango_core::cargo::Throw> {
    if !play.at_the_wheel() || play.menu.no_hints || play.hurry.asked() { return None; }
    play.game.throw_guide()
}

fn show(play: Res<Play>, colours: Res<Colours>, mut visible: Local<bool>,
    mut marks: Query<(&Mark, &mut Transform, &mut MeshMaterial3d<StandardMaterial>, &mut Visibility)>) {
    let guide = guide(&play);
    if !*visible && guide.is_none() { return; }
    *visible = guide.is_some();
    for (mark, mut pose, mut paint, mut visibility) in &mut marks {
        *visibility = Visibility::Hidden;
        let Some(g) = &guide else { continue };
        *pose = match mark {
            Mark::Dot(i) => {
                let Some(&at) = g.path.get(i + 1) else { continue };
                let size = (at.distance(play.view.0) * 0.0036).clamp(0.008, 0.045);
                Transform::from_translation(at).with_scale(Vec3::splat(size))
            }
            Mark::Ring | Mark::Countdown => {
                let Some((at, n)) = g.contact else { continue };
                let mut radius = 0.125;
                if matches!(mark, Mark::Countdown) {
                    if g.wait == 0. { continue; }
                    radius += g.wait * 0.34;
                }
                Transform::from_translation(at + n * 0.022)
                    .with_rotation(Quat::from_rotation_arc(Vec3::Y, n))
                    .with_scale(Vec3::new(radius, 0.12, radius))
            }
        };
        paint.0 = colours.0[usize::from(g.wait == 0.)].clone();
        *visibility = Visibility::Inherited;
    }
}

#[cfg(test)]
#[test]
fn driving_throw_from_the_chase_camera() {
    use crate::input::{Finger, Fingers, tests::{desk, follow_rover, frames, hold}};
    use tango_core::cargo::{Item, ItemKind};
    let mut app = desk();
    follow_rover(&mut app);
    app.init_resource::<Assets<Mesh>>().init_resource::<Assets<StandardMaterial>>()
        .add_systems(Startup, setup).add_systems(Last, show);
    frames(&mut app, 60);
    let ball = {
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let at = game.rover.pos + game.rover.rot * game.arm.spec.base + game.rover.forward() * 0.6;
        game.items.push(Item::on_ground(ItemKind::Ball, &game.world, at.x, at.z, 0.));
        game.items.len() - 1
    };
    hold(&mut app, "CLICK", 0.1);
    frames(&mut app, 105);
    assert_eq!(app.world().resource::<Play>().game.arm.held.map(|h| h.item), Some(ball));
    app.world_mut().resource_mut::<Fingers>().queue.extend([
        (vec![Finger::Click], 0.45),
        (vec![Finger::Click, Finger::named("W").unwrap()], 2.),
    ]);
    let mut seen = [0; 2];
    let mut last = None;
    let mut first_range = None;
    for _ in 0..52 {
        frames(&mut app, 1);
        let world = app.world_mut();
        let mut marks = world.query::<(&Mark, &Transform, &Visibility, &MeshMaterial3d<StandardMaterial>)>();
        let play = world.resource::<Play>();
        let (eye, forward) = play.view;
        for (mark, pose, visibility, paint) in marks.iter(world) {
            if *visibility == Visibility::Hidden || !matches!(mark, Mark::Ring) { continue; }
            let live = paint.0 == world.resource::<Colours>().0[1];
            let dir = (pose.translation - eye).normalize();
            let range = pose.translation.distance(play.game.rover.pos);
            first_range.get_or_insert(range);
            if live && seen[1] == 0 {
                assert!(range > first_range.unwrap() + 1., "driving should extend the throw");
                assert!(pose.translation.distance(last.unwrap()) < 0.5, "jump on release");
            }
            last = Some(pose.translation);
            assert!(forward.angle_between(dir) < 0.525);
            seen[usize::from(live)] += 1;
        }
    }
    assert!(seen[0] > 15 && seen[1] > 0, "{seen:?}");
    app.world_mut().resource_mut::<Fingers>().queue.clear();
    frames(&mut app, 1);
    let world = app.world_mut();
    assert!(world.resource::<Play>().game.arm.held.is_none());
    assert!(world.query_filtered::<&Visibility, With<Mark>>().iter(world).all(|v| *v == Visibility::Hidden));
    for _ in 0..90 {
        frames(&mut app, 1);
        let game = &app.world().resource::<Play>().game;
        let it = &game.items[ball];
        let ground = game.world.height(it.pos.x, it.pos.z);
        if it.pos.y - it.half.y <= ground + 0.01 {
            let error = it.pos.xz().distance(last.unwrap().xz());
            assert!(error < 0.15, "missed by {error} m");
            return;
        }
    }
    panic!("ball never landed");
}
