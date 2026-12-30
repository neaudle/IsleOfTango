// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The houses and what stands round them: painted board walls gone thin
//! in the weather, tin roofs, lean-tos, oil tanks and the
//! posts of the jetty. Everything is drawn from the world's obstacle
//! list, so each is as solid to the rover as it looks. A window is lit
//! only when whoever lives behind it is indoors and still up.

mod hall;
mod houses;
pub(crate) mod shape;
mod skin;

pub(crate) use shape::Bag;

use crate::scene::srgb;
use crate::rest::{Settle, in_detail};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use shape::{Shape, shell};
use skin::texture;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};
use tango_core::game::{sun_height, DUSK};
use tango_core::homes::LAMPS;
use tango_core::lamps::CRADLE;
use tango_core::people::Resident;
use tango_core::world::{Look, Obstacle, World};

/// Bare sheet, as it comes.
const SHEET: u32 = 0x8f989b;
const TRIM: u32 = 0xe9e4d6;
const BARE: u32 = 0x8f897c;
const CONCRETE: u32 = 0x77756f;
const IRON: u32 = 0x2a2c2e;
const TIMBER: u32 = 0x5b5046;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Skin {
    /// Boards laid along the wall, each lapped over the one below.
    Boards,
    /// Boards stood on end.
    Planks,
    /// Corrugated sheet.
    Tin,
    /// Field stones, laid as they came.
    Stone,
}

/// Paints and sheet shared between buildings, and the lights that come on
/// when the day goes.
#[derive(Resource, Default)]
pub struct Kit {
    skins: HashMap<(Skin, u32, u8), Handle<StandardMaterial>>,
    flats: HashMap<u32, Handle<StandardMaterial>>,
    /// The lens of every lamp that burns from dusk to dawn.
    lens: Option<Handle<StandardMaterial>>,
    was: Option<bool>,
}

/// A light that burns from dusk to dawn, and how bright.
#[derive(Component)]
pub struct NightLight(f32);

/// The light of a street lamp, where it stands and its glass.
#[derive(Component)]
pub struct StreetLight {
    at: Vec2,
    lens: Handle<StandardMaterial>,
}

/// The glass of a lamp that is out.
const OUT: u32 = 0x6a6250;

/// What is alight in the fire barrel.
#[derive(Component)]
pub struct Blaze;

/// A length of wood on it, and how much there has to be for this one to show.
#[derive(Component)]
pub struct Fuel(f32);

#[derive(Component)]
pub struct Flame {
    phase: f32,
    rest: Transform,
}

#[derive(Component)]
pub struct Hearthlight;

/// Cloth that the wind keeps moving.
#[derive(Component)]
pub struct Sway {
    phase: f32,
    rest: Transform,
}

impl Sway {
    /// Cloth that hangs from its top edge.
    pub(crate) fn cloth(phase: f32, rest: Transform) -> Sway {
        Sway { phase, rest }
    }
}

impl Kit {
    pub(crate) fn flat(&mut self, materials: &mut Assets<StandardMaterial>, hex: u32) -> Handle<StandardMaterial> {
        self.flats
            .entry(hex)
            .or_insert_with(|| materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: 0.85, cull_mode: None, double_sided: true, ..default() }))
            .clone()
    }

    pub(crate) fn skin(&mut self, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, skin: Skin, hex: u32, wear: u8) -> Handle<StandardMaterial> {
        self.skins
            .entry((skin, hex, wear))
            .or_insert_with(|| {
                let image = images.add(texture(skin, hex, [0.05, 0.2, 0.36, 0.9][wear.min(3) as usize]));
                materials.add(StandardMaterial {
                    base_color_texture: Some(image),
                    perceptual_roughness: if skin == Skin::Tin { 0.6 } else { 0.92 },
                    cull_mode: None,
                    double_sided: true,
                    ..default()
                })
            })
            .clone()
    }

    fn lens(&mut self, materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
        self.lens.get_or_insert_with(|| materials.add(StandardMaterial { base_color: srgb(OUT), ..default() })).clone()
    }
}

/// The paint on a shed's or a lean-to's upright boards.
pub fn plank_paint(world: &World, ob: &Obstacle) -> u32 {
    [BARE, 0x7d5a48, 0x5f6b63, 0x8c3a2d][(world.scatter(ob.centre.x as i32, ob.centre.z as i32, 501) * 4.0) as usize % 4]
}

/// Draws a building or one of the things that stand round it. Returns
/// false for anything else.
#[allow(clippy::too_many_arguments)]
pub fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, world: &World, kit: &mut Kit, people: &[Resident], root: Entity, ob: &Obstacle) -> bool {
    let h = ob.half;
    let r = |salt: u32| world.scatter(ob.centre.x as i32, ob.centre.z as i32, 500 + salt);
    // The ground under its middle, in its own frame.
    let ground = world.height(ob.centre.x, ob.centre.z) - ob.centre.y;
    let mut bag = Bag::default();
    let v = Vec3::new;
    match ob.look {
        Look::House => {
            houses::build(&mut houses::Shop { commands, meshes, materials, images, kit }, world, people, root, ob);
            return true;
        }
        // Drawn with the house it belongs to.
        Look::Porch => {}
        Look::Leanto => {
            let (top, floor) = (h.y, h.y - 2.0);
            let walls = kit.skin(materials, images, Skin::Planks, plank_paint(world, ob), 2);
            let sheet = kit.skin(materials, images, Skin::Tin, SHEET, 2);
            let footing = kit.flat(materials, CONCRETE);
            let dark = kit.flat(materials, 0x3a342e);
            bag.block(&footing, v(h.x * 2.0 - 0.08, floor + h.y, h.z * 2.0 - 0.08), v(0.0, (floor - h.y) * 0.5, 0.0));
            let tile = Vec2::new(1.28, 2.56);
            // One slope, falling away from the house wall it leans on.
            let out = if ob.tint == 1 { 1.0 } else { -1.0 };
            let (hi, lo) = (top + 0.55, top - 0.05);
            bag.add(&walls, shell(h.x, h.z, floor - 0.1, lo, 0.0, tile), Transform::IDENTITY);
            let mut s = Shape::default();
            let (ix, ox, e) = (-out * h.x, out * (h.x + 0.3), h.z + 0.2);
            let down = Vec3::new(out * (h.x * 2.0 + 0.3), lo - hi - 0.08, 0.0).normalize();
            let quad = [v(ox, lo - 0.08, e), v(ox, lo - 0.08, -e), v(ix, hi, -e), v(ix, hi, e)];
            if out > 0.0 {
                s.face(&quad, Vec3::Z, down, tile);
            } else {
                s.face(&[quad[1], quad[0], quad[3], quad[2]], Vec3::Z, down, tile);
            }
            bag.add(&sheet, s.mesh(), Transform::IDENTITY);
            let mut ends = Shape::default();
            for z in [-h.z, h.z] {
                ends.face(&[v(-out * h.x, lo, z), v(out * h.x, lo, z), v(-out * h.x, hi, z)], Vec3::X, Vec3::NEG_Y, tile);
            }
            bag.add(&walls, ends.mesh(), Transform::IDENTITY);
            bag.block(&dark, v(0.06, 1.7, 0.8), v(out * h.x, floor + 0.85, h.z * 0.3));
        }
        Look::Depot => {
            hall::build(&mut houses::Shop { commands, meshes, materials, images, kit }, world, root, ob);
            return true;
        }
        // Drawn with the hall they are part of.
        Look::Wall | Look::Vault => {}
        Look::Workbench => {
            hall::bench(&mut houses::Shop { commands, meshes, materials, images, kit }, root, ob);
            return true;
        }
        Look::Tank => {
            let body = kit.skin(materials, images, Skin::Tin, [0x6f8f7a, 0x9a4a3a, 0xcfd2cc, 0x4f6f8f][ob.tint as usize % 4], 2);
            let wood = kit.flat(materials, TIMBER);
            let iron = kit.flat(materials, IRON);
            let rad = h.z * 0.86;
            let axle = h.y - rad - 0.04;
            bag.round(&body, rad, h.x * 1.8, Transform::from_xyz(0.0, axle, 0.0).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
            for sx in [-0.55, 0.55] {
                let tall = (axle - rad * 0.6 - ground).max(0.1) + 0.3;
                bag.block(&wood, v(0.12, tall, h.z * 2.0), v(sx * h.x, axle - rad * 0.6 - tall * 0.5 + 0.02, 0.0));
            }
            bag.round(&iron, 0.05, 0.12, Transform::from_xyz(h.x * 0.4, axle + rad + 0.04, 0.0));
            bag.round(&iron, 0.015, axle + rad - ground, Transform::from_xyz(-h.x * 0.8, (axle + rad + ground) * 0.5, h.z * 0.5));
        }
        Look::StreetLamp => {
            // A pole with an arm out over the road and a lamp under a tin shade.
            let wood = kit.flat(materials, TIMBER);
            let iron = kit.flat(materials, IRON);
            // A lens of its own: it burns only with a cell in (`tango_core::lamps`).
            let lens = materials.add(StandardMaterial { base_color: srgb(OUT), ..default() });
            bag.round(&wood, 0.075, h.y * 2.0, Transform::IDENTITY);
            bag.block(&iron, v(0.05, 0.05, 1.0), v(0.0, h.y - 0.25, 0.45));
            bag.turned(&iron, v(0.04, 0.04, 0.7), Transform::from_xyz(0.0, h.y - 0.5, 0.3).with_rotation(Quat::from_rotation_x(0.75)));
            bag.block(&iron, v(0.3, 0.06, 0.4), v(0.0, h.y - 0.3, 0.92));
            bag.block(&lens, v(0.2, 0.05, 0.28), v(0.0, h.y - 0.35, 0.92));
            // The cradle for its cell, painted to be found empty, and a cable up the pole.
            let bright = kit.flat(materials, 0xf0662a);
            let (out, up) = (CRADLE.x, ground + CRADLE.y);
            bag.block(&bright, v(0.17, 0.2, 0.014), v(0.0, up, 0.084));
            bag.block(&iron, v(0.17, 0.022, 0.19), v(0.0, up - 0.099, out + 0.005));
            for s in [-1.0, 1.0] {
                bag.block(&iron, v(0.014, 0.09, 0.17), v(s * 0.079, up - 0.05, out));
                bag.block(&iron, v(0.024, 0.05, 0.024), v(s * 0.045, up + 0.115, 0.1));
            }
            bag.block(&iron, v(0.018, h.y - 0.3 - up - 0.1, 0.018), v(0.03, (h.y - 0.3 + up + 0.1) * 0.5, 0.08));
            let at = Vec2::new(ob.centre.x, ob.centre.z);
            commands.spawn((StreetLight { at, lens }, PointLight { color: Color::srgb(1.0, 0.84, 0.62), intensity: 0.0, range: 20.0, shadows_enabled: false, ..default() }, Transform::from_xyz(0.0, h.y - 0.6, 0.92), ChildOf(root)));
        }
        Look::Brazier => {
            // Half an oil drum on bricks, holed for the draught, and what is
            // on it (`tango_core::hearth`).
            let rust = kit.flat(materials, 0x6e4632);
            let dark = kit.flat(materials, 0x1d1a18);
            let brick = kit.flat(materials, 0x8a5a48);
            let log = kit.flat(materials, 0x5a4634);
            for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                bag.block(&brick, v(0.2, 0.1, 0.12), v(sx * 0.17, ground + 0.05, sz * 0.17));
            }
            let (foot, rim) = (ground + 0.1, h.y);
            bag.round(&rust, h.x * 0.95, rim - foot, Transform::from_xyz(0.0, (rim + foot) * 0.5, 0.0));
            for y in [foot + 0.02, (foot + rim) * 0.5, rim - 0.02] {
                bag.round(&rust, h.x, 0.035, Transform::from_xyz(0.0, y, 0.0));
            }
            bag.round(&dark, h.x * 0.86, 0.02, Transform::from_xyz(0.0, rim + 0.002, 0.0));
            for k in 0..6 {
                let turn = Quat::from_rotation_y(k as f32 * 2.1 + 0.3) * Quat::from_rotation_z(0.42 + 0.1 * (k % 3) as f32);
                let at = Transform::from_xyz(0.0, rim + 0.03 + 0.022 * k as f32, 0.0).with_rotation(turn);
                commands.spawn((Fuel(k as f32 * 0.5), Mesh3d(meshes.add(Cuboid::new(0.5, 0.085, 0.085))), MeshMaterial3d(log.clone()), at, Visibility::Hidden, ChildOf(root)));
            }
            let blaze = commands.spawn((Blaze, Transform::from_xyz(0.0, rim, 0.0), Visibility::Hidden, ChildOf(root))).id();
            let mut glow = |hex: u32, power: LinearRgba| materials.add(StandardMaterial { base_color: srgb(hex), emissive: power, unlit: false, ..default() });
            let (outer, inner, coals) = (glow(0xff7a22, LinearRgba::rgb(1.9, 0.36, 0.02)), glow(0xffb040, LinearRgba::rgb(2.6, 0.95, 0.08)), glow(0xc03a10, LinearRgba::rgb(2.0, 0.25, 0.02)));
            // The holes low in the drum show the coals behind them.
            for k in 0..10 {
                let a = k as f32 * TAU / 10.0;
                let at = Transform::from_xyz(a.sin() * h.x * 0.955, foot - rim + 0.16, a.cos() * h.x * 0.955).with_rotation(Quat::from_rotation_y(a));
                commands.spawn((Mesh3d(meshes.add(Cuboid::new(0.045, 0.045, 0.012))), MeshMaterial3d(coals.clone()), at, NotShadowCaster, ChildOf(blaze)));
            }
            for k in 0..7 {
                let a = k as f32 * 2.4;
                let out = if k == 0 { 0.0 } else { 0.05 + 0.1 * r(20 + k) };
                let (wide, tall) = (0.1 - 0.05 * out / 0.15, 0.62 - 1.9 * out);
                let rest = Transform::from_xyz(a.sin() * out, 0.02, a.cos() * out);
                let tongue = |s: f32| Mesh::from(Cone::new(wide * s, tall * s)).translated_by(Vec3::Y * tall * s * 0.5);
                let flame = commands.spawn((Flame { phase: k as f32 * 1.7, rest }, rest, Visibility::Inherited, ChildOf(blaze))).id();
                commands.spawn((Mesh3d(meshes.add(tongue(1.0))), MeshMaterial3d(if k % 2 == 0 { inner.clone() } else { outer.clone() }), Transform::IDENTITY, NotShadowCaster, ChildOf(flame)));
            }
            commands.spawn((Hearthlight, PointLight { color: Color::srgb(1.0, 0.56, 0.24), intensity: 0.0, range: 13.0, shadows_enabled: false, ..default() }, Transform::from_xyz(0.0, 0.55, 0.0), ChildOf(blaze)));
        }
        Look::Bollard => {
            let iron = kit.flat(materials, IRON);
            bag.round(&iron, h.x * 0.8, h.y * 2.0, Transform::IDENTITY);
            bag.round(&iron, h.x * 1.25, 0.07, Transform::from_xyz(0.0, h.y - 0.035, 0.0));
        }
        Look::Pile => {
            let tar = kit.flat(materials, 0x4a3f35);
            let cap = kit.flat(materials, 0x7b6f5f);
            bag.round(&tar, h.x * 0.95, h.y * 2.0 + 2.4, Transform::from_xyz(0.0, -1.2, 0.0).with_rotation(Quat::from_rotation_y(ob.tint as f32)));
            bag.round(&cap, h.x, 0.05, Transform::from_xyz(0.0, h.y, 0.0));
        }
        _ => return false,
    }
    bag.spawn(commands, meshes, root);
    true
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (lights, street_lights, windows, breeze, fires).in_set(crate::Stage::Surroundings));
}

/// A house with somebody living in it, as far as the street can tell.
#[derive(Component)]
struct Lived {
    house: usize,
    glass: Handle<StandardMaterial>,
    lit: bool,
}

/// Window glass, with a lamp behind it or not.
fn pane(lit: bool) -> StandardMaterial {
    let (tint, emissive) = if lit { (0xffd890, LinearRgba::rgb(2.6, 1.5, 0.5)) } else { (0x26323c, LinearRgba::BLACK) };
    StandardMaterial { base_color: srgb(tint), emissive, perceptual_roughness: 0.25, ..default() }
}

/// A house is lit while somebody is in and up. What they do there is their own affair.
fn windows(play: Res<crate::Play>, mut homes: Query<&mut Lived>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let minute = play.game.minute_of_day();
    let dark = sun_height(minute) - play.game.sky.gloom() < DUSK && LAMPS.contains(&minute);
    for mut home in &mut homes {
        let lit = dark && play.game.people.iter().any(|p| !p.outdoors() && p.under() == Some(home.house));
        if lit != home.lit
            && let Some(glass) = materials.get_mut(&home.glass)
        {
            *glass = pane(lit);
            home.lit = lit;
        }
    }
}

/// Lamps come on at dusk.
fn lights(play: Res<crate::Play>, mut kit: ResMut<Kit>, mut lamps: Query<(&NightLight, &mut PointLight)>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let minute = play.game.minute_of_day();
    // Fog and heavy rain bring them on in the daytime too.
    let dark = sun_height(minute) - play.game.sky.gloom() < DUSK;
    if kit.was != Some(dark) {
        kit.was = Some(dark);
        for (lamp, mut light) in &mut lamps {
            light.intensity = if dark { lamp.0 } else { 0.0 };
        }
        if let Some(lens) = kit.lens.as_ref().and_then(|h| materials.get_mut(h)) {
            glass(lens, dark);
        }
    }
}

fn glass(lens: &mut StandardMaterial, lit: bool) {
    lens.base_color = srgb(if lit { 0xffe2a8 } else { OUT });
    lens.emissive = if lit { LinearRgba::rgb(9.0, 5.6, 2.2) } else { LinearRgba::BLACK };
}

/// A street lamp burns while the game says that one does.
fn street_lights(play: Res<crate::Play>, mut lamps: Query<(&StreetLight, &mut PointLight)>, mut materials: ResMut<Assets<StandardMaterial>>) {
    for (lamp, mut light) in &mut lamps {
        let lit = play.game.lamplight.iter().any(|l| l.distance(lamp.at) < 0.5);
        if lit != (light.intensity > 0.0) {
            light.intensity = if lit { 240_000.0 } else { 0.0 };
            if let Some(lens) = materials.get_mut(&lamp.lens) {
                glass(lens, lit);
            }
        }
    }
}

/// The fire is as big as what is on it. The flames lean with the wind, and
/// the light of it only tells once the day is going.
#[allow(clippy::type_complexity)]
fn fires(
    time: Res<Time>,
    play: Res<crate::Play>,
    mut size: Local<f32>,
    mut blazes: Query<(&mut Visibility, &mut Transform), (With<Blaze>, Without<Flame>)>,
    mut fuel: Query<(&Fuel, &mut Visibility), Without<Blaze>>,
    mut flames: Query<(&Flame, &mut Transform)>,
    mut lights: Query<&mut PointLight, With<Hearthlight>>,
) {
    let hearth = &play.game.hearth;
    for (fuel, mut seen) in &mut fuel {
        seen.set_if_neq(if hearth.wood > fuel.0 { Visibility::Inherited } else { Visibility::Hidden });
    }
    // It catches over a few seconds, and goes down as slowly.
    let to = if hearth.lit { 0.62 + 0.36 * hearth.wood } else { 0.0 };
    let ease = if play.shot.is_some() { 1.0 } else { 1.0 - (-0.6 * time.delta_secs()).exp() };
    *size += (to - *size) * ease;
    let lit = *size > 0.08;
    for (mut seen, mut at) in &mut blazes {
        seen.set_if_neq(if lit { Visibility::Inherited } else { Visibility::Hidden });
        // Up more than out: the barrel is only so wide.
        at.scale = Vec3::new(size.min(1.35), *size, size.min(1.35));
    }
    if !lit {
        return;
    }
    let t = time.elapsed_secs();
    let wind = play.game.sky.wind;
    for (flame, mut at) in &mut flames {
        let lick = 0.78 + 0.2 * (t * 7.0 + flame.phase).sin() + 0.12 * (t * 13.0 + flame.phase * 2.3).sin();
        let lean = Quat::from_rotation_x(0.05 * wind.length().min(6.0) + 0.1 * (t * 5.0 + flame.phase).sin()) * Quat::from_rotation_z(0.12 * (t * 4.1 + flame.phase * 1.9).sin());
        at.settle(flame.rest * Transform::from_rotation(lean).with_scale(Vec3::new(1.0, lick, 1.0)));
    }
    let dark = 1.0 - ((sun_height(play.game.minute_of_day()) - play.game.sky.gloom()) / 0.35).clamp(0.0, 0.92);
    for mut light in &mut lights {
        light.range = 11.0 + 5.0 * *size;
        light.intensity = 130_000.0 * *size * *size * dark * (0.9 + 0.07 * (t * 9.0).sin() + 0.05 * (t * 14.3).sin());
    }
}

/// Pennants lift and fall.
pub fn breeze(
    time: Res<Time>,
    play: Res<crate::Play>,
    mut things: Query<(&Sway, &mut Transform, &GlobalTransform)>,
    cam: Single<(&Transform, &Projection), (With<crate::MainCam>, Without<Sway>)>,
) {
    let everything = play.cam == crate::CamMode::Cinema || play.shot.is_some();
    let t = time.elapsed_secs();
    // A stiff wind stands them out from the pole.
    let blow = (play.game.sky.wind.length() / 5.5).clamp(0.25, 2.2);
    for (sway, mut at, place) in &mut things {
        // One across the bay hangs still for all anyone can tell.
        if !everything && !in_detail(cam.0, cam.1, place.translation(), 3.0) {
            continue;
        }
        let quick = 0.7 + 0.3 * blow;
        let lift = (0.22 + 0.16 * (t * 1.7 * quick + sway.phase).sin() + 0.06 * (t * 4.3 * quick + sway.phase * 2.0).sin()) * blow;
        let to = sway.rest * Transform::from_rotation(Quat::from_rotation_x(lift));
        at.settle(to);
    }
}
