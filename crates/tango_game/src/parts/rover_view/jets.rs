// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The pulsejets (`tango_core/src/rover/jets.rs`): the pipes, the fire that
//! comes out of them, and how hot they are, which is the only gauge there is.

use super::body::{AMBER, BRASS, CREAM, DARK, IRON, RUST, STEEL};
use super::casting::Casting;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use tango_core::cargo::ItemKind;
use tango_core::rover::parts::Slot;
use tango_core::rover::{jets::Jet, RoverSpec};

/// Half as long as a pipe is, mm.
const LONG: f32 = 400.0;
const CRIMSON: u32 = 0xb7322c;

/// Either end of a pipe, by where that is bolted on.
#[derive(Component)]
pub(super) struct Pipe(Slot);

/// The hot end of one.
#[derive(Component)]
pub(super) struct Hot;

/// What comes out of one: which, and whether it is the bright part in the middle.
#[derive(Component)]
pub(super) struct Flame(Slot, bool);

#[derive(Component)]
pub(super) struct Glare;

/// The end that stays cool enough for paint, along Z with its nose to -Z.
fn nose() -> Casting {
    let mut c = Casting::default();
    let turned = |c: &mut Casting, rgb: u32, ring: &[(f32, f32)]| {
        c.set(Casting::round(rgb, ring), Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), Vec3::ZERO);
    };
    // A brass mouth with a gauze in it, a red cowl and a fat cream belly.
    turned(&mut c, BRASS, &[(24.0, -LONG + 10.0), (34.0, -LONG), (41.0, -LONG + 8.0), (39.0, -LONG + 34.0)]);
    c.boss(DARK, [0.0, 0.0, -LONG + 14.0], Vec3::Z, 30.0, 6.0);
    for a in [0.0, 1.05, 2.1] {
        c.prism(STEEL, [0.0, 0.0, -LONG + 9.0], Quat::from_rotation_z(a), 4.0, &[[-31.0, -2.0], [31.0, -2.0], [31.0, 2.0], [-31.0, 2.0]]);
    }
    turned(&mut c, CRIMSON, &[(39.0, -LONG + 34.0), (47.0, -LONG + 60.0), (56.0, -LONG + 104.0)]);
    turned(&mut c, CREAM, &[(56.0, -LONG + 104.0), (58.0, -LONG + 140.0), (58.0, -LONG + 236.0), (55.0, -LONG + 262.0)]);
    turned(&mut c, IRON, &[(59.0, -LONG + 126.0), (61.0, -LONG + 130.0), (61.0, -LONG + 144.0), (59.0, -LONG + 148.0)]);
    turned(&mut c, IRON, &[(59.0, -LONG + 222.0), (61.0, -LONG + 226.0), (61.0, -LONG + 240.0), (59.0, -LONG + 244.0)]);
    // A plug and its lead on top, and a patch somebody riveted on.
    c.boss(BRASS, [0.0, 58.0, -LONG + 186.0], Vec3::Y, 9.0, 10.0);
    c.case(AMBER, [0.0, 60.0, -LONG + 160.0], [6.0, 4.0, 44.0], 1.5);
    c.case(RUST, [-52.0, -18.0, -LONG + 188.0], [14.0, 34.0, 46.0], 4.0);
    c
}

/// The end that does not.
fn pipe() -> Casting {
    let ring = [(55.0, -LONG + 262.0), (50.0, -LONG + 300.0), (36.0, -LONG + 390.0), (30.0, -LONG + 450.0), (29.0, LONG - 60.0), (32.0, LONG - 30.0), (39.0, LONG), (34.0, LONG - 2.0), (25.0, LONG - 40.0)];
    let mut c = Casting::default();
    c.set(Casting::round(STEEL, &ring), Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), Vec3::ZERO);
    c.boss(DARK, [0.0, 0.0, LONG - 34.0], Vec3::Z, 28.0, 4.0);
    c
}

/// One as it lies.
pub(super) fn lying() -> Casting {
    let mut c = nose();
    c.set(pipe(), Quat::IDENTITY, Vec3::ZERO);
    c
}

/// Where a pipe is on the rover: in line with its push.
fn hung(spec: &RoverSpec, slot: Slot, swung: f32) -> Transform {
    let (at, turn) = spec.place(slot, ItemKind::PulseJet);
    let swings = if slot == Slot::Tail { Quat::from_rotation_y(swung) } else { Quat::IDENTITY };
    Transform::from_translation(at).with_rotation(swings * turn)
}

pub(super) fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, spec: &RoverSpec) {
    let pipes: Vec<Slot> = spec.bolts().filter(|(_, kind)| *kind == ItemKind::PulseJet).map(|(slot, _)| slot).collect();
    if pipes.is_empty() {
        return;
    }
    let (front, tail) = (meshes.add(nose().mesh()), meshes.add(pipe().mesh()));
    let paint = materials.add(StandardMaterial { perceptual_roughness: 0.6, ..default() });
    // A metre long, its foot at the mouth of the pipe, to be drawn as long as it is.
    let tongue = |wide: f32| Mesh::from(Cone { radius: wide, height: 1.0 }).translated_by(Vec3::Y * 0.5).rotated_by(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
    let fire = |glow: LinearRgba| StandardMaterial { base_color: glow.into(), unlit: true, alpha_mode: AlphaMode::Add, ..default() };
    let coats = [materials.add(fire(LinearRgba::rgb(2.6, 0.55, 0.06))), materials.add(fire(LinearRgba::rgb(3.0, 3.0, 4.2)))];
    let tongues = [meshes.add(tongue(0.056)), meshes.add(tongue(0.03))];
    let mut behind = Vec3::ZERO;
    for &slot in &pipes {
        let metal = materials.add(StandardMaterial { perceptual_roughness: 0.45, metallic: 0.3, ..default() });
        let at = hung(spec, slot, 0.0);
        commands.spawn((Pipe(slot), Mesh3d(front.clone()), MeshMaterial3d(paint.clone()), at, ChildOf(root)));
        commands.spawn((Pipe(slot), Hot, Mesh3d(tail.clone()), MeshMaterial3d(metal), at, ChildOf(root)));
        for k in 0..2 {
            commands.spawn((Flame(slot, k == 1), Mesh3d(tongues[k].clone()), MeshMaterial3d(coats[k].clone()), Transform::from_scale(Vec3::ZERO), Visibility::Hidden, NotShadowCaster, ChildOf(root)));
        }
        behind += at.transform_point(Vec3::Z) / pipes.len() as f32;
    }
    commands.spawn((Glare, PointLight { color: Color::srgb(1.0, 0.62, 0.3), intensity: 0.0, range: 9.0, shadows_enabled: false, ..default() }, Transform::from_translation(behind), ChildOf(root)));
}

/// The one on the tail swings with the wheel.
pub(super) fn swing(play: Res<crate::Play>, mut pipes: Query<(&Pipe, &mut Transform)>) {
    let r = &play.game.rover;
    for (Pipe(slot), mut at) in &mut pipes {
        let pose = match &play.workshop {
            Some(bench) => hung(&bench.view(&play.game).spec, *slot, 0.),
            None => hung(&r.spec, *slot, r.swung()),
        };
        at.set_if_neq(pose);
    }
}

/// The colour iron goes: nothing to see at first, then dull red, orange and nearly white.
fn hot(heat: f32) -> LinearRgba {
    let h = ((heat - 0.12) / 0.88).clamp(0.0, 1.0);
    LinearRgba::rgb(3.2 * h.powf(1.4), 1.1 * h.powf(3.0), 0.25 * h.powf(7.0))
}

/// How long each tongue is, m, and how wide next to how it was made.
fn licks(jet: Jet, bright: bool) -> Vec3 {
    // They beat, and faster than anybody can see: each picture catches one somewhere else.
    let beat = 0.82 + 0.18 * (jet.heat * 911.0).sin();
    let (long, wide) = if bright { (0.24, 0.9) } else { (0.62 + 0.3 * jet.heat, 1.0) };
    let roar = jet.roars();
    Vec3::new(wide * (0.4 + 0.6 * roar), wide * (0.4 + 0.6 * roar), long * roar * beat)
}

pub(super) fn burn(
    play: Res<crate::Play>,
    pipes: Query<(&Pipe, &MeshMaterial3d<StandardMaterial>), With<Hot>>,
    mut flames: Query<(&Flame, &mut Transform, &mut Visibility)>,
    mut glare: Query<&mut PointLight, With<Glare>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let r = &play.game.rover;
    for (Pipe(slot), handle) in &pipes {
        let jet = r.jet(*slot);
        let glow = hot(jet.heat);
        if materials.get(&handle.0).is_some_and(|m| m.emissive != glow)
            && let Some(m) = materials.get_mut(&handle.0)
        {
            m.emissive = glow;
            // Hot iron is dark but for its own light.
            m.base_color = Color::linear_rgb(1.0, 1.0, 1.0).mix(&Color::linear_rgb(0.12, 0.08, 0.07), (jet.heat * 2.5).min(1.0));
        }
    }
    for (Flame(slot, bright), mut at, mut seen) in &mut flames {
        let jet = r.jet(*slot);
        let lit = jet.fire > 0.02;
        seen.set_if_neq(if lit { Visibility::Inherited } else { Visibility::Hidden });
        if lit {
            let pipe = hung(&r.spec, *slot, r.swung());
            *at = Transform::from_translation(pipe.transform_point(Vec3::Z * (LONG - 24.0) * 0.001)).with_rotation(pipe.rotation).with_scale(licks(jet, *bright));
        }
    }
    let lumens = 55_000.0 * r.roars() + 8_000.0 * r.heat() * r.heat();
    for mut light in &mut glare {
        if light.intensity != lumens {
            light.intensity = lumens;
        }
    }
}
