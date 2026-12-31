// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A bowl in one hand and a spoon in the other (`people/sup.rs` in the core says how far they have
//! got with it). Both are the size of whoever is eating: a big paw gets a big bowl.

use super::bodies::{PALM, Rest};
use super::{Bone, Puppet};
use crate::things::turned;
use bevy::prelude::*;
use tango_core::people::sup::Supping;

/// How far the bowl of the spoon is from the fist, in heights.
const SPOON: f32 = 0.1;
/// How high the lip of a bowl is, and how far out, in heights.
const LIP: f32 = 0.034;
const WIDE: f32 = 0.056;

/// Where the middle of a palm has ended up.
fn palm(out: &[(Bone, Transform)], rest: &Rest, h: f32, s: i8) -> Option<Vec3> {
    let hand = out.iter().find(|(b, _)| *b == Bone::Hand(s))?.1;
    Some(hand.translation + hand.rotation * (rest.arm * Vec3::new(s as f32, 1.0, 1.0)) * PALM * h)
}

/// Where this palm goes on the way up to the mouth: the spoon's own length out from it, to the
/// right and below, and the lip of the bowl right at it.
pub(super) fn to_mouth(sup: &Supping, s: i8, h: f32, mouth: Vec3, from: Vec3) -> Vec3 {
    if s > 0 {
        from.lerp(mouth + Vec3::new(0.62, -0.42, -0.66).normalize() * SPOON * h, sup.spoon)
    } else {
        from.lerp(mouth + Vec3::new(0.0, -0.045, -0.045) * h, sup.tip)
    }
}

/// Put them where the hands are. `mouth` and all of this is in the figure's own space, facing -z.
pub(super) fn held(sup: &Supping, rest: &Rest, h: f32, mouth: Vec3, out: &mut Vec<(Bone, Transform)>) {
    let gone = Transform::from_scale(Vec3::ZERO);
    let hands = palm(out, rest, h, -1).zip(palm(out, rest, h, 1)).filter(|_| sup.out);
    let Some((left, right)) = hands else {
        out.extend([Bone::Bowl, Bone::Broth, Bone::Spoon].map(|b| (b, gone)));
        return;
    };
    // Up on the fingers, and over towards their mouth for the last of it.
    let turn = Quat::from_rotation_x(1.05 * sup.tip);
    let bowl = Transform::from_translation(left + Vec3::Y * 0.014 * h).with_rotation(turn).with_scale(Vec3::splat(h));
    // Whichever way the bowl is, what is in it lies level enough not to look at.
    let deep = 0.007 + (LIP - 0.011) * sup.full;
    let wide = WIDE * (0.5 + 0.42 * sup.full);
    let broth = if sup.full > 0.02 { bowl * Transform::from_xyz(0.0, deep, 0.0).with_scale(Vec3::new(wide, 1.0, wide)) } else { gone };
    let into = bowl.transform_point(Vec3::new(0.012, 0.016, 0.0));
    let to = into.lerp(mouth, sup.spoon);
    let along = (to - right).normalize_or(Vec3::NEG_X);
    // Level, so as not to lose any.
    let up = (Vec3::Y - along * along.y).normalize_or(Vec3::NEG_Z);
    let lie = Quat::from_mat3(&Mat3::from_cols(up.cross(along), up, along));
    let spoon = Transform::from_translation(right).with_rotation(lie).with_scale(Vec3::splat(h));
    out.extend([(Bone::Bowl, bowl), (Bone::Broth, broth), (Bone::Spoon, spoon)]);
}

fn tint(mesh: Mesh, hex: u32) -> Mesh {
    let colour = crate::faces::sculpt::hex(hex).extend(1.0).to_array();
    let n = mesh.count_vertices();
    mesh.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![colour; n]).with_removed_attribute(Mesh::ATTRIBUTE_UV_0)
}

/// Standing on the origin: glazed inside, bare clay under, and a stripe where the one meets the other.
fn bowl() -> Mesh {
    let outside = [(0.001, 0.0), (0.024, 0.0), (0.026, 0.004), (0.043, 0.014), (0.0525, 0.025)];
    let stripe = [(0.0525, 0.025), (WIDE, LIP), (0.0535, LIP + 0.0015)];
    let inside = [(0.0535, LIP + 0.0015), (0.049, 0.024), (0.038, 0.012), (0.02, 0.0055), (0.001, 0.005)];
    let mut all = tint(turned(&outside, 24), 0xa8714a);
    for (line, hex) in [(&stripe[..], 0x2f5f73), (&inside[..], 0xe8dcc2)] {
        all.merge(&tint(turned(line, 24), hex)).expect("the same attributes in every part");
    }
    all
}

/// A disc of it, one across. Its height is already in heights.
fn broth() -> Mesh {
    turned(&[(1.0, -0.001), (0.97, 0.0004), (0.5, 0.0), (0.001, 0.0)], 20).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![crate::faces::sculpt::hex(0xd8932f).extend(1.0).to_array(); 80])
}

/// Held at the origin, with the bowl of it out along z.
fn spoon() -> Mesh {
    let mut all = tint(Mesh::from(Capsule3d::new(0.0042, 0.092)).rotated_by(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)).translated_by(Vec3::Z * 0.044), 0xc08a52);
    all.merge(&tint(Mesh::from(Sphere::new(1.0)).scaled_by(Vec3::new(0.011, 0.0045, 0.0155)).translated_by(Vec3::Z * SPOON), 0xb27c46)).expect("the same attributes in every part");
    all
}

type Shared = ([Handle<Mesh>; 3], Handle<StandardMaterial>);

/// Give whoever is eating a bowl and a spoon, and take them off them after.
pub fn lay(mut commands: Commands, play: Res<crate::Play>, mut shared: Local<Option<Shared>>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, figures: Query<(Entity, &Puppet)>, bones: Query<(Entity, &Bone, &ChildOf)>) {
    const ALL: [Bone; 3] = [Bone::Bowl, Bone::Broth, Bone::Spoon];
    let eats = |who: usize| play.game.people.get(who).is_some_and(|p| p.supping().is_some());
    // Nobody has had one yet, and nobody is about to.
    if shared.is_none() && !figures.iter().any(|(_, f)| eats(f.who)) {
        return;
    }
    let mut have: Vec<(Entity, Entity)> = bones.iter().filter(|(_, bone, _)| ALL.contains(bone)).map(|(id, _, of)| (id, of.0)).collect();
    for (root, _) in figures.iter().filter(|(_, f)| eats(f.who)) {
        let before = have.len();
        have.retain(|(_, of)| *of != root);
        if have.len() < before {
            continue;
        }
        let (shapes, glaze) = shared.get_or_insert_with(|| {
            let glaze = materials.add(StandardMaterial { perceptual_roughness: 0.45, reflectance: 0.45, double_sided: true, cull_mode: None, ..default() });
            ([bowl(), broth(), spoon()].map(|m| meshes.add(m)), glaze)
        });
        // Nowhere to be seen until `held` puts them in their hands.
        for (bone, mesh) in ALL.into_iter().zip(shapes) {
            commands.spawn((bone, Mesh3d(mesh.clone()), MeshMaterial3d(glaze.clone()), Transform::from_scale(Vec3::ZERO), Visibility::Inherited, ChildOf(root)));
        }
    }
    for (id, _) in have {
        commands.entity(id).despawn();
    }
}
