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
use bevy::prelude::*;
use shape::{Shape, shell};
use skin::texture;
use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;
use tango_core::game::{sun_height, DUSK};
use tango_core::homes::LAMPS;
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
pub struct NightLight(pub(crate) f32);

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
                let image = images.add(texture(skin, hex, [0.05, 0.2, 0.36][wear.min(2) as usize]));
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

    pub(crate) fn lens(&mut self, materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
        self.lens.get_or_insert_with(|| materials.add(StandardMaterial { base_color: srgb(0x6a6250), ..default() })).clone()
    }
}

/// The paint on a shed's or a lean-to's upright boards.
pub fn plank_paint(world: &World, ob: &Obstacle) -> u32 {
    [BARE, 0x7d5a48, 0x5f6b63, 0x8c3a2d][(world.scatter(ob.centre.x as i32, ob.centre.z as i32, 501) * 4.0) as usize % 4]
}

/// Draws a building or one of the things that stand round it. Returns
/// false for anything else.
#[allow(clippy::too_many_arguments)]
pub fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, world: &World, kit: &mut Kit, root: Entity, ob: &Obstacle) -> bool {
    let h = ob.half;
    // The ground under its middle, in its own frame.
    let ground = world.height(ob.centre.x, ob.centre.z) - ob.centre.y;
    let mut bag = Bag::default();
    let v = Vec3::new;
    match ob.look {
        Look::House => {
            houses::build(&mut houses::Shop { commands, meshes, materials, images, kit }, world, root, ob);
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
            let lens = kit.lens(materials);
            bag.round(&wood, 0.075, h.y * 2.0, Transform::IDENTITY);
            bag.block(&iron, v(0.05, 0.05, 1.0), v(0.0, h.y - 0.25, 0.45));
            bag.turned(&iron, v(0.04, 0.04, 0.7), Transform::from_xyz(0.0, h.y - 0.5, 0.3).with_rotation(Quat::from_rotation_x(0.75)));
            bag.block(&iron, v(0.3, 0.06, 0.4), v(0.0, h.y - 0.3, 0.92));
            bag.block(&lens, v(0.2, 0.05, 0.28), v(0.0, h.y - 0.35, 0.92));
            commands.spawn((NightLight(240_000.0), PointLight { color: Color::srgb(1.0, 0.84, 0.62), intensity: 0.0, range: 20.0, shadows_enabled: false, ..default() }, Transform::from_xyz(0.0, h.y - 0.6, 0.92), ChildOf(root)));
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
        Look::Culvert => {
            // A face of old stone with a coping, and a rusty pipe through it with the dark inside.
            let stone = kit.flat(materials, 0x5e5b54);
            let coping = kit.flat(materials, 0x726e65);
            let rust = kit.flat(materials, 0x74492f);
            let dark = kit.flat(materials, 0x0b0d0e);
            let lying = Quat::from_rotation_x(FRAC_PI_2);
            bag.block(&stone, h * 2.0, Vec3::ZERO);
            bag.block(&coping, v(h.x * 2.0 + 0.18, 0.15, h.z * 2.0 + 0.16), v(0.0, h.y + 0.03, 0.0));
            bag.round(&rust, 0.56, 0.3, Transform::from_xyz(0.0, -0.08, h.z).with_rotation(lying));
            bag.round(&dark, 0.5, 0.31, Transform::from_xyz(0.0, -0.08, h.z).with_rotation(lying));
        }
        _ => return false,
    }
    bag.spawn(commands, meshes, root);
    true
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (lights, windows, breeze).in_set(crate::Stage::Surroundings));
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
        let lit = dark && play.game.people.iter().any(|p| !p.outdoors() && p.house == Some(home.house));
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
            lens.base_color = srgb(if dark { 0xffe2a8 } else { 0x6a6250 });
            lens.emissive = if dark { LinearRgba::rgb(9.0, 5.6, 2.2) } else { LinearRgba::BLACK };
        }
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
