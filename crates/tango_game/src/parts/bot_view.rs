// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Auklet, the depot's cooler, as you see it on the road: the same low hull on
//! the same frame as the player's rover, in the depot's slate and white
//! with an orange nose, a plain rack and an amber beacon where an arm
//! would go. Built from its own `RoverSpec`, so it sits where its physics is.

use crate::rover_view::{RearLenses, lamp_image, set_glow};
use crate::scene::srgb;
use crate::rest::Settle;
use bevy::prelude::*;
use tango_core::face::Glyph;
use tango_core::kit::SCREEN_Y;

#[derive(Component)]
pub struct BotBody;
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
    let deck = crate::chassis_view::DECK;
    let gear = crate::chassis_view::Look::new(&mut materials, 0x3c4038, 0xe0672a, 0x6f746c);
    crate::chassis_view::install(&mut commands, &mut meshes, &mut materials, root, &bot.rover, true, &gear);
    crate::chassis_view::bay(&mut commands, &mut meshes, root, &spec, &gear);
    crate::chassis_view::tub(&mut commands, &mut meshes, root, &spec, &gear, &slate, &white);
    let (long, mid) = (h.z - crate::chassis_view::tub_front(&spec), crate::chassis_view::BAY * 0.5);
    for sx in [-1.0, 1.0] {
        part(&mut commands, &mut meshes, root, block(0.004, 0.016, long * 0.94), &white, at(sx * (h.x + 0.001), -h.y + deck + 0.018, mid).with_rotation(Quat::from_rotation_x(sx * 0.012)));
        part(&mut commands, &mut meshes, root, block(0.02, 0.022, 0.08), &slate_worn, at(sx * (h.x + 0.007), -h.y + deck + 0.018, -0.12));
    }
    // A stores plate on the back and a patch where the paint has gone.
    part(&mut commands, &mut meshes, root, block(0.11, 0.032, 0.004), &white, at(-0.06, 0.044, h.z + 0.002));
    part(&mut commands, &mut meshes, root, block(0.06, 0.007, 0.005), &steel, at(-0.06, 0.05, h.z + 0.003));
    part(&mut commands, &mut meshes, root, block(0.04, 0.006, 0.005), &steel, at(-0.07, 0.036, h.z + 0.003));
    part(&mut commands, &mut meshes, root, block(0.004, 0.03, 0.1), &slate_worn, at(h.x + 0.0015, 0.044, 0.22));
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
    part(&mut commands, &mut meshes, root, block(0.05, 0.03, 0.05), &frame, at(0.0, h.y + 0.004, -h.z + 0.06));
    part(&mut commands, &mut meshes, root, block(0.11, 0.012, 0.1), &steel, at(0.0, h.y + 0.02, -h.z + 0.06));
    part(&mut commands, &mut meshes, root, block(0.07, 0.03, 0.07), &frame, at(0.0, h.y + 0.043, -h.z + 0.06));
    part(&mut commands, &mut meshes, root, Mesh::from(Cylinder::new(0.012, 0.07)), &steel, at(0.0, h.y + 0.095, -h.z + 0.06));
    part(&mut commands, &mut meshes, root, Mesh::from(Cylinder::new(0.03, 0.035)), &amber, at(0.0, h.y + 0.145, -h.z + 0.06));
    part(&mut commands, &mut meshes, root, Mesh::from(Cylinder::new(0.034, 0.008)), &steel, at(0.0, h.y + 0.166, -h.z + 0.06));

    // The frame under it, and the orange nose bar that gives it its name.
    let belly = -h.y;
    part(&mut commands, &mut meshes, root, block(h.x * 2.0 + 0.1, 0.035, 0.03), &frame, at(0.0, belly + 0.02, h.z + 0.035));
    part(&mut commands, &mut meshes, root, block(h.x * 2.0 + 0.1, 0.05, 0.036), &orange, at(0.0, belly + 0.025, -(h.z + 0.036)));
    let warm = paint(&mut materials, 0xffefc4, 0.25, 0.1);
    let rear = RearLenses::install(&mut commands, &mut meshes, &mut materials, root, &frame, h, o);
    commands.insert_resource(BotLenses { warm: warm.clone(), rear, beacon: amber });
    for sx in [-1.0, 1.0] {
        let x = sx * h.x * 0.7;
        part(&mut commands, &mut meshes, root, block(0.075, 0.03, 0.02), &orange, at(x, belly + 0.158, -(h.z + 0.004)));
        part(&mut commands, &mut meshes, root, Mesh::from(Cylinder::new(0.022, 0.014)), &warm, at(x, belly + 0.185, -(h.z + 0.008)).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)));
    }
    // One lamp's worth of light on the road ahead after dark.
    commands.spawn((
        ChildOf(root),
        BotBeam,
        SpotLight { color: srgb(0xffdfac), intensity: 0.0, range: 14.0, inner_angle: 0.14, outer_angle: 0.5, shadows_enabled: false, ..default() },
        at(0.0, belly + 0.185, -(h.z + 0.03)).looking_to(Vec3::new(0.0, 0.03, -1.0), Vec3::Y),
    ));

    // The same round screen on the nose.
    let screen = commands.spawn((at(0.0, SCREEN_Y, -(h.z + 0.008)).with_rotation(Quat::from_rotation_x(0.22)), Visibility::Visible)).id();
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

    // Wheels: white hubs gone grey.
    let r = spec.wheel_radius;
    let tyres = crate::tyre_view::Tyres::new(&mut meshes, r);
    let cap = meshes.add(Cylinder::new(r * 0.5, 0.076));
    let hub = paint(&mut materials, 0xbfc1b8, 0.7, 0.1);
    for (i, w) in spec.wheels.iter().enumerate() {
        let (wheel, rolling) = tyres.install(&mut commands, root, i, true, &rubber);
        crate::chassis_view::carrier(&mut commands, &mut meshes, wheel, w.attach.x.signum(), w.steers, &gear);
        let side = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let mut kids = vec![
            commands.spawn((Mesh3d(cap.clone()), MeshMaterial3d(hub.clone()), Transform::from_rotation(side))).id(),
        ];
        // One orange spoke mark per hub, so the spin reads from a distance.
        kids.push(
            commands
                .spawn((Mesh3d(meshes.add(block(0.012, r * 0.8, 0.02))), MeshMaterial3d(orange.clone()), Transform::from_xyz(w.attach.x.signum() * 0.036, r * 0.22, 0.0)))
                .id(),
        );
        commands.entity(rolling).add_children(&kids);
    }
}

pub fn sync(
    play: Res<crate::Play>,
    mut body: Query<&mut Transform, With<BotBody>>,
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
