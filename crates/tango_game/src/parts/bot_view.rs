// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Auklet, the depot's cooler, as you see it on the road: the same tub on
//! the same frame as the player's rover, in the depot's slate and white
//! with an orange nose, a plain rack and an amber beacon where an arm
//! would go. Built from its own `RoverSpec`, so it sits where its physics is.

use crate::rover_view::{RearLenses, lamp_image, set_glow};
use crate::scene::srgb;
use crate::rest::Settle;
use bevy::prelude::*;
use tango_core::face::Glyph;

#[derive(Component)]
pub struct BotBody;
#[derive(Component)]
pub struct BotWheel(usize);
#[derive(Component)]
pub struct BotFace {
    lamps: Handle<Image>,
    last: Glyph,
}
#[derive(Component)]
pub struct BotBeam;

#[derive(Resource)]
pub struct BotLenses {
    warm: Handle<StandardMaterial>,
    rear: RearLenses,
    beacon: Handle<StandardMaterial>,
}

fn paint(materials: &mut Assets<StandardMaterial>, hex: u32, rough: f32, metal: f32) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, metallic: metal, ..default() })
}

fn part(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, mesh: Mesh, material: &Handle<StandardMaterial>, at: Transform) -> Entity {
    let child = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(material.clone()), at)).id();
    commands.entity(root).add_child(child);
    child
}

fn glyph(play: &crate::Play) -> Option<Glyph> {
    let game = &play.game;
    game.bot.as_ref().map(|bot| bot.glyph(game.clock / tango_core::game::TIME_RATE, &game.rover, &game.people))
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, sync.in_set(crate::Stage::Show));
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let Some(bot) = &play.game.bot else {
        return;
    };
    let spec = bot.rover.spec.clone();
    let slate = paint(&mut materials, 0x46525e, 0.6, 0.0);
    let slate_worn = paint(&mut materials, 0x5d6973, 0.85, 0.0);
    let white = paint(&mut materials, 0xe9e6dc, 0.65, 0.0);
    let orange = paint(&mut materials, 0xe0672a, 0.6, 0.0);
    let frame = paint(&mut materials, 0x3c4038, 0.75, 0.3);
    let steel = paint(&mut materials, 0x2b2d30, 0.5, 0.6);
    let rubber = paint(&mut materials, 0x1b1b1d, 0.95, 0.0);
    let glass = paint(&mut materials, 0x0d1412, 0.2, 0.0);

    let root = commands.spawn((BotBody, Transform::from_translation(bot.rover.pos).with_rotation(bot.rover.rot), Visibility::Visible)).id();
    let h = spec.body_half;
    let o = spec.body_offset;
    let block = |x: f32, y: f32, z: f32| Mesh::from(Cuboid::new(x, y, z));
    let at = |x: f32, y: f32, z: f32| Transform::from_xyz(o.x + x, o.y + y, o.z + z);

    // The tub: slate, with a white lid and a white band low along each
    // side, hand painted and not quite level.
    let lid = 0.10;
    part(&mut commands, &mut meshes, root, block(h.x * 2.0, h.y * 2.0 - lid, h.z * 2.0), &slate, at(0.0, -lid * 0.5, 0.0));
    part(&mut commands, &mut meshes, root, block(h.x * 2.0 + 0.02, lid, h.z * 2.0 + 0.02), &white, at(0.0, h.y - lid * 0.5, 0.0));
    part(&mut commands, &mut meshes, root, block(h.x * 2.0 + 0.006, 0.012, h.z * 2.0 + 0.006), &steel, at(0.0, h.y - lid, 0.0));
    for sx in [-1.0, 1.0] {
        part(&mut commands, &mut meshes, root, block(0.004, 0.05, h.z * 1.7), &white, at(sx * (h.x + 0.001), -h.y + 0.07, 0.0).with_rotation(Quat::from_rotation_x(sx * 0.012)));
        part(&mut commands, &mut meshes, root, block(0.02, 0.05, 0.18), &slate_worn, at(sx * (h.x + 0.008), 0.03, 0.0));
    }
    // A stores plate on the back and a patch where the paint has gone.
    part(&mut commands, &mut meshes, root, block(0.11, 0.07, 0.004), &white, at(-0.06, 0.0, h.z + 0.002));
    part(&mut commands, &mut meshes, root, block(0.06, 0.012, 0.005), &steel, at(-0.06, 0.012, h.z + 0.003));
    part(&mut commands, &mut meshes, root, block(0.04, 0.012, 0.005), &steel, at(-0.07, -0.012, h.z + 0.003));
    part(&mut commands, &mut meshes, root, block(0.004, 0.11, 0.16), &slate_worn, at(h.x + 0.001, -0.02, 0.14));
    // The rack: the same low welded rail, with a rope mat for the tins.
    {
        use tango_core::cargo::{RACK_FRONT, RAIL_H, RAIL_T};
        let front = -h.z + RACK_FRONT;
        let (mid, len) = ((front + h.z) * 0.5, h.z - front);
        let bar = 0.012;
        for sx in [-1.0, 1.0] {
            part(&mut commands, &mut meshes, root, block(bar, bar, len), &steel, at(sx * (h.x - RAIL_T * 0.5), h.y + RAIL_H - bar * 0.5, mid));
            for z in [front + RAIL_T * 0.5, mid, h.z - RAIL_T * 0.5] {
                part(&mut commands, &mut meshes, root, block(bar, RAIL_H, bar), &steel, at(sx * (h.x - RAIL_T * 0.5), h.y + RAIL_H * 0.5, z));
            }
        }
        for z in [front + RAIL_T * 0.5, h.z - RAIL_T * 0.5] {
            part(&mut commands, &mut meshes, root, block(h.x * 2.0, bar, bar), &steel, at(0.0, h.y + RAIL_H - bar * 0.5, z));
            part(&mut commands, &mut meshes, root, block(bar, RAIL_H, bar), &steel, at(0.0, h.y + RAIL_H * 0.5, z));
        }
        let mat = paint(&mut materials, 0xb59a6a, 0.95, 0.0);
        part(&mut commands, &mut meshes, root, block(h.x * 2.0 - 0.05, 0.004, len - 0.04), &mat, at(0.0, h.y + 0.002, mid));
    }
    // Where the player's rover has an arm, this one has a stub post with an
    // amber beacon: it goes about its round with nobody watching it.
    let amber = materials.add(StandardMaterial { base_color: srgb(0xe8a020), perceptual_roughness: 0.3, ..default() });
    part(&mut commands, &mut meshes, root, block(0.10, 0.06, 0.10), &frame, at(0.0, h.y + 0.03, -h.z + 0.06));
    part(&mut commands, &mut meshes, root, Mesh::from(Cylinder::new(0.012, 0.07)), &steel, at(0.0, h.y + 0.095, -h.z + 0.06));
    part(&mut commands, &mut meshes, root, Mesh::from(Cylinder::new(0.03, 0.035)), &amber, at(0.0, h.y + 0.145, -h.z + 0.06));
    part(&mut commands, &mut meshes, root, Mesh::from(Cylinder::new(0.034, 0.008)), &steel, at(0.0, h.y + 0.166, -h.z + 0.06));

    // The frame under it, and the orange nose bar that gives it its name.
    let belly = -h.y;
    part(&mut commands, &mut meshes, root, block(h.x * 1.8, 0.03, h.z * 2.0 + 0.06), &frame, at(0.0, belly - 0.012, 0.0));
    part(&mut commands, &mut meshes, root, block(h.x * 2.0 + 0.1, 0.035, 0.03), &frame, at(0.0, belly + 0.02, h.z + 0.035));
    part(&mut commands, &mut meshes, root, block(h.x * 2.0 + 0.1, 0.05, 0.036), &orange, at(0.0, belly + 0.025, -(h.z + 0.036)));
    part(&mut commands, &mut meshes, root, block(h.x * 1.1, 0.03, 0.02), &orange, at(0.0, belly + 0.075, -(h.z + 0.012)));
    let warm = paint(&mut materials, 0xffefc4, 0.25, 0.1);
    let rear = RearLenses::install(&mut commands, &mut meshes, &mut materials, root, &frame, h, o);
    commands.insert_resource(BotLenses { warm: warm.clone(), rear, beacon: amber });
    for sx in [-1.0, 1.0] {
        let x = sx * h.x * 0.7;
        part(&mut commands, &mut meshes, root, Mesh::from(Cylinder::new(0.026, 0.014)), &warm, at(x, belly + 0.085, -(h.z + 0.006)).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)));
    }
    // One lamp's worth of light on the road ahead after dark.
    commands.spawn((
        ChildOf(root),
        BotBeam,
        SpotLight { color: srgb(0xffdfac), intensity: 0.0, range: 14.0, inner_angle: 0.14, outer_angle: 0.5, shadows_enabled: false, ..default() },
        at(0.0, belly + 0.085, -(h.z + 0.03)).looking_to(Vec3::new(0.0, 0.03, -1.0), Vec3::Y),
    ));

    // The same round screen on the nose.
    let screen = commands.spawn((at(0.0, 0.0, -(h.z + 0.008)).with_rotation(Quat::from_rotation_x(0.22)), Visibility::Visible)).id();
    commands.entity(root).add_child(screen);
    let turned = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let bezel = commands.spawn((Mesh3d(meshes.add(Cylinder::new(0.078, 0.02))), MeshMaterial3d(white.clone()), Transform::from_rotation(turned))).id();
    let pane = commands
        .spawn((Mesh3d(meshes.add(Cylinder::new(0.066, 0.004))), MeshMaterial3d(glass), Transform::from_xyz(0.0, 0.0, -0.011).with_rotation(turned)))
        .id();
    commands.entity(screen).add_children(&[bezel, pane]);
    let first = glyph(&play).unwrap_or_default();
    let lamps = images.add(lamp_image(&first));
    let lit = materials.add(StandardMaterial {
        base_color: srgb(0xffb347),
        base_color_texture: Some(lamps.clone()),
        alpha_mode: AlphaMode::Mask(0.5),
        unlit: true,
        ..default()
    });
    let grid = commands
        .spawn((
            BotFace { lamps, last: first },
            Mesh3d(meshes.add(Rectangle::new(0.094, 0.094))),
            MeshMaterial3d(lit),
            Transform::from_xyz(0.0, 0.0, -0.0135).with_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
        ))
        .id();
    commands.entity(screen).add_child(grid);

    // Wheels and struts: white hubs gone grey.
    let r = spec.wheel_radius;
    let tyre = meshes.add(Cylinder::new(r, 0.07));
    let cap = meshes.add(Cylinder::new(r * 0.5, 0.076));
    let lug = meshes.add(block(0.074, 0.02, 0.028));
    let hub = paint(&mut materials, 0xbfc1b8, 0.7, 0.1);
    for (i, w) in spec.wheels.iter().enumerate() {
        part(&mut commands, &mut meshes, root, block(0.022, spec.strut, 0.022), &steel, Transform::from_translation(w.attach - Vec3::Y * spec.strut * 0.5));
        let reach = w.attach.x.abs() - h.x * 0.8;
        part(&mut commands, &mut meshes, root, block(reach, 0.02, 0.03), &frame, Transform::from_xyz(w.attach.x.signum() * (h.x * 0.8 + reach * 0.5), w.attach.y, w.attach.z));
        let wheel = commands.spawn((BotWheel(i), Transform::from_translation(w.attach), Visibility::Visible)).id();
        commands.entity(root).add_child(wheel);
        let side = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let mut kids = vec![
            commands.spawn((Mesh3d(tyre.clone()), MeshMaterial3d(rubber.clone()), Transform::from_rotation(side))).id(),
            commands.spawn((Mesh3d(cap.clone()), MeshMaterial3d(hub.clone()), Transform::from_rotation(side))).id(),
        ];
        for k in 0..10 {
            let a = k as f32 / 10.0 * std::f32::consts::TAU;
            kids.push(
                commands
                    .spawn((Mesh3d(lug.clone()), MeshMaterial3d(rubber.clone()), Transform::from_xyz(0.0, a.cos() * r, a.sin() * r).with_rotation(Quat::from_rotation_x(a))))
                    .id(),
            );
        }
        // One orange spoke mark per hub, so the spin reads from a distance.
        kids.push(
            commands
                .spawn((Mesh3d(meshes.add(block(0.012, r * 0.8, 0.02))), MeshMaterial3d(orange.clone()), Transform::from_xyz(w.attach.x.signum() * 0.036, r * 0.22, 0.0)))
                .id(),
        );
        commands.entity(wheel).add_children(&kids);
    }
}

pub fn sync(
    play: Res<crate::Play>,
    mut body: Query<&mut Transform, With<BotBody>>,
    mut wheels: Query<(&BotWheel, &mut Transform), Without<BotBody>>,
    mut screens: Query<(&mut BotFace, &MeshMaterial3d<StandardMaterial>)>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    lenses: Option<Res<BotLenses>>,
    mut beams: Query<(&mut SpotLight, &mut Visibility), With<BotBeam>>,
) {
    let game = &play.game;
    let Some(bot) = &game.bot else {
        return;
    };
    let rover = &bot.rover;
    for mut t in &mut body {
        let (translation, rotation) = game.shown_pose(rover.pos, rover.rot, rover.vel, rover.ang);
        let scale = t.scale;
        t.settle(Transform { translation, rotation, scale });
    }
    for (view, mut t) in &mut wheels {
        let w = &rover.wheels[view.0];
        let translation = rover.spec.wheels[view.0].attach - Vec3::Y * (rover.spec.strut - w.compression);
        let rotation = Quat::from_rotation_y(-w.steer) * Quat::from_rotation_x(-w.angle);
        let scale = t.scale;
        t.settle(Transform { translation, rotation, scale });
    }
    if let Some(now) = glyph(&play) {
        for (mut face, material) in &mut screens {
            if face.last != now {
                face.last = now;
                let _ = images.insert(face.lamps.id(), lamp_image(&now));
                let _ = materials.get_mut(&material.0);
            }
        }
    }
    let sun = game.light_at(rover.pos.xz());
    let (head, reverse) = rover.lamps(sun);
    for (mut light, mut visibility) in &mut beams {
        visibility.set_if_neq(if head { Visibility::Inherited } else { Visibility::Hidden });
        let intensity = if head { 900_000.0 } else { 0.0 };
        if light.intensity != intensity {
            light.intensity = intensity;
        }
    }
    let Some(lenses) = lenses else {
        return;
    };
    // The beacon turns while it is under way, and flashes fast when it is in trouble.
    let real = game.clock / tango_core::game::TIME_RATE;
    let live = !rover.flooded && rover.battery_wh > 0.0;
    let beat = if rover.tipped() { real.rem_euclid(0.5) < 0.25 } else { bot.driver.is_some() && real.rem_euclid(1.6) < 0.5 };
    set_glow(&mut materials, &lenses.warm, head, LinearRgba::rgb(6.0, 4.8, 2.6));
    set_glow(&mut materials, &lenses.beacon, live && beat, LinearRgba::rgb(5.0, 2.6, 0.3));
    lenses.rear.update(&mut materials, head, reverse, rover.brake_lights());
}
