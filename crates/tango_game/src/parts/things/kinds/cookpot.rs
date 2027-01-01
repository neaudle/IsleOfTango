// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The cookpot: black iron with a lip gone bright from the ladle, a hoop to carry it by, and as
//! much stew in it as there is. It steams for as long as there is any.

use super::*;
use crate::models::model;
use bevy::light::NotShadowCaster;
use tango_core::cargo::ADRIFT;

pub struct View;

#[derive(Component)]
struct Stew(usize);

/// One puff of steam off it.
#[derive(Component)]
struct Puff(usize);

const PUFFS: usize = 9;
/// How long one lasts, s, and how fast it goes up, m/s.
const LASTS: f32 = 2.6;
const RISES: f32 = 0.34;
/// How far up the lip is, and how deep a full one is, in the pot's own frame, m.
const LIP: f32 = 0.055;
const FLOOR: f32 = -0.095;

impl Drawn for View {
    fn build(commands: &mut Commands, _: &mut Assets<Mesh>, _: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        commands.spawn((model!("cookpot.glb"), Transform::IDENTITY, ChildOf(root)));
        commands.spawn((Stew(thing.index), model!("stew.glb"), Transform::IDENTITY, Visibility::Hidden, ChildOf(root)));
    }

    fn plugin(app: &mut App) {
        app.add_systems(Startup, steam).add_systems(Update, (stew.in_set(crate::Stage::Show), rise.in_set(crate::Stage::Surroundings)));
    }
}

/// How full it is, 0 to 1. What it weighs over an empty one is what is in it.
fn full(it: &tango_core::cargo::Item) -> f32 {
    ((it.mass - ItemKind::Cookpot.build().1) / tango_core::feast::FULL).clamp(0.0, 1.0)
}

fn stew(play: Res<crate::Play>, mut all: Query<(&Stew, &mut Transform, &mut Visibility)>) {
    for (s, mut t, mut seen) in &mut all {
        let Some(it) = play.game.items.get(s.0) else { continue };
        let full = full(it);
        seen.set_if_neq(if full > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
        // It draws in towards the bottom.
        let wide = (0.89 + 0.70 * full).min(1.07).min(1.30 - 0.30 * full);
        t.settle(Transform::from_xyz(0.0, FLOOR + (LIP - 0.02 - FLOOR) * full, 0.0).with_scale(Vec3::new(wide, 1.0, wide)));
    }
}

fn steam(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    if play.game.item_of(ItemKind::Cookpot).is_none() {
        return;
    }
    let soft = images.add(crate::hearth_view::wisp());
    let sheet = meshes.add(Rectangle::new(2.0, 2.0));
    for n in 0..PUFFS {
        let vapour = materials.add(StandardMaterial { base_color: Color::srgba(0.95, 0.96, 0.97, 0.0), base_color_texture: Some(soft.clone()), alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, reflectance: 0.0, ..default() });
        commands.spawn((Puff(n), Mesh3d(sheet.clone()), MeshMaterial3d(vapour), Transform::IDENTITY, Visibility::Hidden, NotShadowCaster));
    }
}

/// It goes by the island's clock, so a picture of a minute is always the same one.
fn rise(play: Res<crate::Play>, eye: Single<&Transform, (With<crate::MainCam>, Without<Puff>)>, mut materials: ResMut<Assets<StandardMaterial>>, mut puffs: Query<(&Puff, &mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>)>) {
    let game = &play.game;
    let Some(it) = game.item_of(ItemKind::Cookpot).map(|i| &game.items[i]) else { return };
    let full = full(it);
    let shown = full > 0.0 && it.pos != ADRIFT && eye.translation.distance(it.pos) < 70.0;
    let wind = if shown { game.sky_at(it.pos.xz()).wind } else { Vec2::ZERO };
    for (Puff(n), mut t, mut seen, paint) in &mut puffs {
        seen.set_if_neq(if shown { Visibility::Visible } else { Visibility::Hidden });
        if !shown {
            continue;
        }
        let age = ((game.clock / tango_core::game::TIME_RATE / LASTS as f64) + *n as f64 / PUFFS as f64).fract() as f32;
        let (gone, turn) = (age * LASTS, *n as f32 * 2.4);
        let sway = (gone * 2.1 + turn).sin() * 0.05 * age;
        let from = Vec3::new(turn.cos() * 0.07, LIP, turn.sin() * 0.07);
        let off = Vec3::new(wind.x * 0.06 * gone * age + sway, RISES * gone, wind.y * 0.06 * gone * age - sway);
        *t = Transform::from_translation(it.pos + it.rot * from + off).with_rotation(eye.rotation).with_scale(Vec3::splat(0.05 + 0.17 * age));
        if let Some(m) = materials.get_mut(&paint.0) {
            m.base_color.set_alpha(0.34 * (0.4 + 0.6 * full) * (age * 7.0).min(1.0) * (1.0 - age).powf(1.4));
        }
    }
}
