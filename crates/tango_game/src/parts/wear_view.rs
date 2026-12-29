// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What shows on the rover's body of where it has been: mud creeping up
//! the tub from the wheels, pale scrapes where it met a wall, and the
//! things people have fixed to it. All of it is drawn from the game's own
//! record, so it is the same machine after a save and in every view.

use crate::chassis_view::{BAY, DECK, LID, cowl, flank, tub_front, waist};
use crate::scene::srgb;
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::{FRAC_PI_2, PI};
use tango_core::noise::{noise, rand01};
use tango_core::rover::RoverSpec;
use tango_core::wear::{KEEPSAKES, Keepsake};

const MUD: [f32; 3] = [0.33, 0.27, 0.2];

/// The sheets of mud over the sides of the hull.
#[derive(Component)]
pub struct MudSkin;
/// Where the scrapes hang: its children are redrawn when a new one lands.
#[derive(Component)]
pub struct ScuffRoot;
#[derive(Component)]
pub struct Token(Keepsake);
/// The loose black disc in a googly eye, which goes wherever down is.
#[derive(Component)]
pub struct Pupil;
/// How far the pupil can roll from the middle of its dome, m.
const ROLL: f32 = 0.017;

#[derive(Resource)]
pub struct WearLook {
    mud: Handle<StandardMaterial>,
    tyre: Handle<StandardMaterial>,
    hub: Handle<StandardMaterial>,
    streak: Handle<Mesh>,
    pale: Handle<StandardMaterial>,
    dark: Handle<StandardMaterial>,
}

/// A picture of spatter: how much mud it takes before each speck shows,
/// kept in the alpha so the one sheet fills in from the wheels upward.
fn spatter() -> Image {
    let (w, h) = (96usize, 48usize);
    let mut data = vec![0u8; w * h * 4];
    for row in 0..h {
        for col in 0..w {
            let u = col as f32 / (w - 1) as f32;
            let up = 1.0 - row as f32 / (h - 1) as f32;
            // Thickest behind each wheel, where it is thrown.
            let arch = (-((u - 0.14) / 0.13).powi(2)).exp() + (-((u - 0.86) / 0.13).powi(2)).exp();
            let blotch = noise(u * 9.0, up * 4.5, 77) * 0.22;
            let speck = rand01(col as i32, row as i32, 5) * 0.34;
            let need = (0.04 + up * (0.95 - 0.3 * arch) + blotch + speck - 0.12).clamp(0.03, 1.5);
            let shade = 0.82 + 0.3 * rand01(col as i32 / 2, row as i32 / 2, 9);
            let at = (row * w + col) * 4;
            for c in 0..3 {
                data[at + c] = (MUD[c] * shade * 255.0).clamp(0.0, 255.0) as u8;
            }
            data[at + 3] = ((1.0 - need).clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    let mut image = Image::new(Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    image.sampler = ImageSampler::nearest();
    image
}

fn paint(materials: &mut Assets<StandardMaterial>, hex: u32, rough: f32) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, ..default() })
}

/// The materials the wheels wear, so they can dirty without the rest of the rubber doing so.
pub fn wheel_paint(materials: &mut Assets<StandardMaterial>) -> (Handle<StandardMaterial>, Handle<StandardMaterial>) {
    (paint(materials, 0x1b1b1d, 0.95), paint(materials, 0xe6dcc3, 0.6))
}

#[allow(clippy::too_many_arguments)]
pub fn install(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    root: Entity,
    whip: Entity,
    spec: &RoverSpec,
    tyre: Handle<StandardMaterial>,
    hub: Handle<StandardMaterial>,
) {
    let (h, o) = (spec.body_half, spec.body_offset);
    let mud = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(spatter())),
        alpha_mode: AlphaMode::Mask(1.0),
        perceptual_roughness: 0.97,
        ..default()
    });
    // One sheet a hair off each panel below the lid: the tray, the cowl
    // and the flanks between the wheels, right down to the sills.
    let tall = h.y * 2.0 - LID - DECK;
    let y = o.y + (DECK - LID) * 0.5;
    let front = tub_front(spec);
    let off = 0.0048;
    let sheets = [
        (h.z - front, Vec3::new(h.x + off, y, BAY * 0.5), FRAC_PI_2),
        (h.z - front, Vec3::new(-h.x - off, y, BAY * 0.5), -FRAC_PI_2),
        (h.x * 2.0, Vec3::new(0.0, y, h.z + off), 0.0),
    ];
    let (wide, [fore, aft], side) = (cowl(spec), waist(spec), flank(spec));
    let cowl = h.y * 2.0 - DECK - 0.006;
    let up = o.y - h.y + DECK + cowl * 0.5;
    let (nose, middle) = (front + h.z - 0.016, (fore + aft) * 0.5);
    let flank = DECK - 0.012;
    let low = o.y - h.y + 0.012 + flank * 0.5;
    let sheets = sheets.map(|(wide, at, turn)| (wide, tall, at, turn)).into_iter().chain([
        (wide * 2.0, cowl, Vec3::new(0.0, up, -h.z - 0.001), PI),
        (nose, cowl, Vec3::new(wide + off, up, front - 0.012 - nose * 0.5), FRAC_PI_2),
        (nose, cowl, Vec3::new(-wide - off, up, front - 0.012 - nose * 0.5), -FRAC_PI_2),
        // On the right it lies on the battery, inside its niche.
        (aft - fore - 0.032, flank - 0.022, Vec3::new(side - 0.0055, low, middle), FRAC_PI_2),
        (aft - fore, flank, Vec3::new(-side - 0.0065, low, middle), -FRAC_PI_2),
    ]);
    for (wide, tall, at, turn) in sheets {
        commands.spawn((
            ChildOf(root),
            MudSkin,
            Mesh3d(meshes.add(Rectangle::new(wide, tall))),
            MeshMaterial3d(mud.clone()),
            Transform::from_translation(Vec3::new(o.x, 0.0, o.z) + at).with_rotation(Quat::from_rotation_y(turn)),
            Visibility::Hidden,
        ));
    }
    commands.spawn((ChildOf(root), ScuffRoot, Transform::IDENTITY, Visibility::Visible));

    // The keepsakes, each where the hand that gave it reached.
    let token = |commands: &mut Commands, k: Keepsake, parent: Entity, at: Vec3| commands.spawn((ChildOf(parent), Token(k), Transform::from_translation(at), Visibility::Hidden)).id();
    let mut piece = |commands: &mut Commands, parent: Entity, mesh: Mesh, material: &Handle<StandardMaterial>, at: Transform| {
        commands.spawn((ChildOf(parent), Mesh3d(meshes.add(mesh)), MeshMaterial3d(material.clone()), at)).id()
    };
    let block = |x: f32, y: f32, z: f32| Mesh::from(Cuboid::new(x, y, z));
    let cord = paint(materials, 0x2b2622, 0.9);
    for k in KEEPSAKES {
        let at = k.mount(spec);
        match k {
            Keepsake::RedStripe => {
                // One pass of a loaded brush, running out to the right, and two runs.
                let red = materials.add(StandardMaterial { base_color: srgb(crate::scene::SKIFF_RED), perceptual_roughness: 0.35, ..default() });
                let t = token(commands, k, root, at + Vec3::new(0.0, 0.0, 0.006));
                piece(commands, t, block(h.x * 1.5, 0.028, 0.003), &red, Transform::from_xyz(-0.02, 0.0, 0.0).with_rotation(Quat::from_rotation_z(0.035)));
                piece(commands, t, block(h.x * 0.4, 0.018, 0.003), &red, Transform::from_xyz(h.x * 0.76, 0.008, 0.0).with_rotation(Quat::from_rotation_z(0.07)));
                piece(commands, t, block(0.01, 0.02, 0.003), &red, Transform::from_xyz(-0.09, -0.014, 0.0));
                piece(commands, t, block(0.008, 0.014, 0.003), &red, Transform::from_xyz(0.03, -0.012, 0.0));
            }
            Keepsake::BathToken => {
                // A disc of cedar as big as a biscuit, with a wave cut in it.
                let cedar = paint(materials, 0xd8a468, 0.8);
                let burnt = paint(materials, 0x4a2c1a, 0.9);
                let red = paint(materials, 0xc23b2e, 0.8);
                let t = token(commands, k, root, at);
                piece(commands, t, Cylinder::new(0.003, 0.06).into(), &red, Transform::from_xyz(0.018, -0.012, 0.0).with_rotation(Quat::from_rotation_z(0.6)));
                let face = Quat::from_rotation_z(FRAC_PI_2);
                piece(commands, t, Cylinder::new(0.036, 0.009).into(), &cedar, Transform::from_xyz(0.034, -0.072, 0.0).with_rotation(face));
                for (y, z) in [(-0.066, -0.014), (-0.074, 0.0), (-0.066, 0.014)] {
                    piece(commands, t, block(0.011, 0.005, 0.017), &burnt, Transform::from_xyz(0.034, y, z).with_rotation(Quat::from_rotation_x(if z == 0.0 { 0.0 } else { z.signum() * -0.5 })));
                }
            }
            Keepsake::CorkFloat => {
                // On a short cord: it has to clear the tyre when the spring is right down.
                let cork = paint(materials, 0xc58a4e, 0.9);
                let band = paint(materials, 0x1f7a78, 0.6);
                let t = token(commands, k, root, at);
                piece(commands, t, Cylinder::new(0.003, 0.045).into(), &cord, Transform::from_xyz(0.02, -0.005, 0.0).with_rotation(Quat::from_rotation_z(0.75)));
                piece(commands, t, Sphere::new(0.034).into(), &cork, Transform::from_xyz(0.038, -0.06, 0.0).with_scale(Vec3::new(1.0, 1.35, 1.0)));
                piece(commands, t, Cylinder::new(0.0352, 0.012).into(), &band, Transform::from_xyz(0.038, -0.06, 0.0));
            }
            Keepsake::Ribbon => {
                // On the whip itself, so it swings with it.
                let green = paint(materials, 0x3f8f55, 0.7);
                let t = token(commands, k, whip, Vec3::new(0.0, 0.3, 0.0));
                piece(commands, t, block(0.012, 0.02, 0.012), &green, Transform::IDENTITY);
                piece(commands, t, block(0.004, 0.026, 0.17), &green, Transform::from_xyz(0.0, -0.012, 0.09).with_rotation(Quat::from_rotation_x(0.18)));
                piece(commands, t, block(0.004, 0.022, 0.11), &green, Transform::from_xyz(0.0, -0.03, 0.06).with_rotation(Quat::from_rotation_x(0.5)));
            }
            Keepsake::StoresTag => {
                let yellow = paint(materials, 0xe0a81c, 0.6);
                let t = token(commands, k, root, at);
                piece(commands, t, Cylinder::new(0.002, 0.03).into(), &cord, Transform::from_xyz(0.0, -0.005, 0.0));
                piece(commands, t, block(0.05, 0.07, 0.004), &yellow, Transform::from_xyz(0.0, -0.05, -0.012).with_rotation(Quat::from_rotation_x(-0.25) * Quat::from_rotation_z(0.12)));
                piece(commands, t, block(0.03, 0.006, 0.005), &cord, Transform::from_xyz(0.0, -0.05, -0.0125).with_rotation(Quat::from_rotation_x(-0.25) * Quat::from_rotation_z(0.12)));
                piece(commands, t, block(0.02, 0.006, 0.005), &cord, Transform::from_xyz(-0.004, -0.064, -0.016).with_rotation(Quat::from_rotation_x(-0.25) * Quat::from_rotation_z(0.12)));
            }
            Keepsake::WoolTuft => {
                let wool = paint(materials, 0xf1ead9, 1.0);
                let t = token(commands, k, root, at);
                for (x, y, z, r) in [(-0.012, 0.0, 0.0, 0.034), (-0.02, -0.03, 0.022, 0.028), (-0.018, -0.028, -0.024, 0.026), (-0.03, -0.055, 0.0, 0.022)] {
                    piece(commands, t, Sphere::new(r).into(), &wool, Transform::from_xyz(x, y, z));
                }
            }
            Keepsake::GooglyEye => {
                // A white dome a good deal bigger than the lens beside it,
                // stuck on a little crooked, with a pupil loose inside.
                let white = paint(materials, 0xf6f4ec, 0.25);
                let black = paint(materials, 0x0c0c0d, 0.3);
                let t = token(commands, k, root, at + Vec3::new(0.0, 0.0, -0.004));
                let flat = Quat::from_rotation_x(FRAC_PI_2);
                piece(commands, t, Cylinder::new(0.04, 0.006).into(), &black, Transform::from_rotation(flat));
                piece(commands, t, Sphere::new(0.037).into(), &white, Transform::from_xyz(0.0, 0.0, -0.004).with_scale(Vec3::new(1.0, 1.0, 0.3)));
                let pupil = piece(commands, t, Cylinder::new(0.018, 0.004).into(), &black, Transform::from_xyz(0.0, -ROLL, -0.015).with_rotation(flat));
                commands.entity(pupil).insert(Pupil);
            }
            Keepsake::DeckMat => {
                // Ferry-deck rubber across the load floor, ribs athwart, one
                // corner cut a little short.
                let rubber = paint(materials, 0x3a4043, 0.95);
                let rib = paint(materials, 0x566065, 0.9);
                let t = token(commands, k, root, at + Vec3::new(h.x, -0.0185, 0.0));
                piece(commands, t, block(h.x * 1.8, 0.003, 0.4), &rubber, Transform::IDENTITY);
                for n in 0..13 {
                    let short = if n == 0 { 0.03 } else { 0.0 };
                    piece(commands, t, block(h.x * 1.76 - short, 0.003, 0.01), &rib, Transform::from_xyz(short * 0.5, 0.002, (n as f32 - 6.0) * 0.03));
                }
            }
            Keepsake::Raddle => {
                let raddle = paint(materials, 0xa6402f, 0.95);
                // On the end of the lid, beside the stop lamp.
                let t = token(commands, k, root, at + Vec3::new(0.0, 0.0, 0.0022));
                let flat = Quat::from_rotation_x(FRAC_PI_2);
                piece(commands, t, Cylinder::new(0.026, 0.003).into(), &raddle, Transform::from_rotation(flat).with_scale(Vec3::new(1.2, 1.0, 0.75)));
                piece(commands, t, Cylinder::new(0.01, 0.003).into(), &raddle, Transform::from_xyz(0.032, 0.01, 0.0).with_rotation(flat));
                piece(commands, t, Cylinder::new(0.007, 0.003).into(), &raddle, Transform::from_xyz(-0.034, -0.012, 0.0).with_rotation(flat));
            }
        }
    }
    let streak = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let pale = paint(materials, 0xd6e3da, 0.9);
    let dark = paint(materials, 0x8a8474, 0.9);
    commands.insert_resource(WearLook { mud, tyre, hub, streak, pale, dark });
}

fn towards(from: u32, to: [f32; 3], k: f32) -> Color {
    let c = [(from >> 16) as u8, (from >> 8) as u8, from as u8].map(|c| c as f32 / 255.0);
    Color::srgb(c[0] + (to[0] - c[0]) * k, c[1] + (to[1] - c[1]) * k, c[2] + (to[2] - c[2]) * k)
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (sync, roll).in_set(crate::Stage::Show));
}

/// The pupil of a googly eye lies wherever down is for the rover just now,
/// and is thrown about by every bump on the way.
fn roll(play: Res<crate::Play>, time: Res<Time>, mut pupils: Query<&mut Transform, With<Pupil>>, mut at: Local<(Vec2, Vec2, Vec3)>) {
    if pupils.is_empty() || !play.game.wear.has(Keepsake::GooglyEye) {
        return;
    }
    let dt = if play.paused || play.waiting { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()).min(0.05) };
    let rover = &play.game.rover;
    // What the eye feels, in its own frame: gravity, less however the nose is being thrown.
    let (place, speed, last) = &mut *at;
    let accel = if dt > 0.0 { (rover.vel - *last) / dt } else { Vec3::ZERO };
    *last = rover.vel;
    let felt = rover.rot.inverse() * (Vec3::NEG_Y * 9.8 - accel.clamp_length_max(30.0));
    // A disc sliding in a shallow dish: pulled along, a little damped, kept in by the rim.
    *speed += (Vec2::new(felt.x, felt.y) * 0.35 - *speed * 9.0) * dt;
    *place += *speed * dt;
    if place.length() > ROLL {
        *place = place.normalize() * ROLL;
        let out = place.normalize();
        *speed -= out * speed.dot(out).max(0.0) * 1.5;
    }
    for mut pupil in &mut pupils {
        pupil.translation.x = place.x;
        pupil.translation.y = place.y;
    }
}

/// Draw the rover as worn as the game says it is.
fn sync(
    play: Res<crate::Play>,
    look: Res<WearLook>,
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut skins: Query<&mut Visibility, (With<MudSkin>, Without<Token>)>,
    mut tokens: Query<(&Token, &mut Visibility), Without<MudSkin>>,
    scuffs: Single<(Entity, Option<&Children>), With<ScuffRoot>>,
    mut last: Local<(f32, usize, f64)>,
) {
    let wear = &play.game.wear;
    for (token, mut seen) in &mut tokens {
        seen.set_if_neq(if wear.has(token.0) { Visibility::Inherited } else { Visibility::Hidden });
    }
    // Mud: only touch the materials when there is a visible step to take.
    // A rebuilt rover has its sheets and scrapes to be put on again.
    let rebuilt = look.is_changed();
    if rebuilt || (wear.mud - last.0).abs() > 0.004 || (wear.mud == 0.0) != (last.0 == 0.0) {
        last.0 = wear.mud;
        for mut seen in &mut skins {
            seen.set_if_neq(if wear.mud > 0.02 { Visibility::Inherited } else { Visibility::Hidden });
        }
        if let Some(m) = materials.get_mut(&look.mud) {
            m.alpha_mode = AlphaMode::Mask((1.0 - wear.mud).clamp(0.02, 1.0));
        }
        if let Some(m) = materials.get_mut(&look.tyre) {
            m.base_color = towards(0x1b1b1d, MUD, (wear.mud * 1.6).min(1.0) * 0.75);
        }
        if let Some(m) = materials.get_mut(&look.hub) {
            m.base_color = towards(0xe6dcc3, MUD, (wear.mud * 1.2).min(1.0) * 0.7);
        }
    }
    // Scrapes: drawn again whenever one is added or deepened.
    let sum: f64 = wear.scuffs.iter().map(|s| s.kmh as f64 + s.at[0] as f64).sum();
    if !rebuilt && (wear.scuffs.len(), sum) == (last.1, last.2) {
        return;
    }
    (last.1, last.2) = (wear.scuffs.len(), sum);
    let (root, old) = *scuffs;
    for child in old.into_iter().flatten() {
        commands.entity(*child).despawn();
    }
    let spec = &play.game.rover.spec;
    let (h, o) = (spec.body_half, spec.body_offset);
    for (n, s) in wear.scuffs.iter().enumerate() {
        let at = Vec3::from(s.at);
        let q = at - o;
        // Which face it is on decides which way the streaks lie.
        let (normal, along) = if (h.x - q.x.abs()) < 0.002 {
            (Vec3::X * q.x.signum(), Vec3::Z)
        } else if (h.z - q.z.abs()) < 0.002 {
            (Vec3::Z * q.z.signum(), Vec3::X)
        } else {
            (Vec3::Y * q.y.signum(), Vec3::Z)
        };
        let across = normal.cross(along);
        let on_lid = q.y > h.y - LID;
        let material = if on_lid { &look.dark } else { &look.pale };
        let size = ((s.kmh - 8.0) / 14.0).clamp(0.0, 1.0);
        for k in 0..3 {
            let r = |salt: i32| rand01(n as i32 * 7 + k, salt, 31);
            let len = (0.04 + 0.09 * size) * (0.5 + 0.7 * r(1));
            let tilt = (r(2) - 0.5) * 0.5;
            let dir = (along * tilt.cos() + across * tilt.sin()).normalize();
            let centre = at + normal * 0.0056 + across * ((k as f32 - 1.0) * 0.014 + (r(3) - 0.5) * 0.006) + along * (r(4) - 0.5) * 0.03;
            // Keep it on the panel it belongs to. At the nose what gets
            // hit first is the bumper across the rails.
            let centre = if normal.z < 0.0 {
                Vec3::new(centre.x.clamp(o.x - h.x, o.x + h.x), o.y - h.y + 0.02 + (k as f32 - 1.0) * 0.01, o.z - h.z - 0.051)
            } else {
                Vec3::new(
                    centre.x.clamp(o.x - h.x - 0.006, o.x + h.x + 0.006),
                    centre.y.clamp(o.y - h.y + DECK + 0.008, o.y + h.y + 0.006),
                    centre.z.clamp(o.z + tub_front(spec) + 0.03, o.z + h.z + 0.006),
                )
            };
            let turn = Quat::from_mat3(&Mat3::from_cols(dir, normal.cross(dir), normal));
            commands.spawn((
                ChildOf(root),
                Mesh3d(look.streak.clone()),
                MeshMaterial3d(material.clone()),
                Transform { translation: centre, rotation: turn, scale: Vec3::new(len, 0.005 + 0.005 * r(5), 0.0016) },
            ));
        }
    }
}
