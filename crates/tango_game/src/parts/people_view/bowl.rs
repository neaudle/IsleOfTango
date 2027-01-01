// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A bowl in one hand and a spoon in the other (`people/sup.rs` in the core says how far they have
//! got with it). Both are the size of whoever is eating: a big paw gets a big bowl.

use super::bodies::{PALM, Rest};
use super::{Bone, Puppet};
use crate::models::model;
use bevy::prelude::*;
use tango_core::people::sup::Supping;

/// How far the bowl of the spoon is from the fist, in heights.
const SPOON: f32 = 0.1;
/// How high the lip of a bowl is, in heights.
const LIP: f32 = 0.034;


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
        out.extend(DISHES.map(|b| (b, gone)));
        return;
    };
    // Up on the fingers, and over towards their mouth for the last of it.
    let turn = Quat::from_rotation_x(1.05 * sup.tip);
    let bowl = Transform::from_translation(left + Vec3::Y * 0.014 * h).with_rotation(turn).with_scale(Vec3::splat(h));
    // Match the three slopes inside the glazed bowl.
    let deep = 0.007 + (LIP - 0.011) * sup.full;
    let wide = (0.026 + 2.1 * (deep - 0.007)).min(0.039 + 0.92 * (deep - 0.013)).min(0.050 + 0.33 * (deep - 0.025));
    let broth = if sup.full > 0.02 { bowl * Transform::from_xyz(0.0, deep, 0.0).with_scale(Vec3::splat(wide / 0.14)) } else { gone };
    let into = bowl.transform_point(Vec3::new(0.012, deep - 0.003, 0.0));
    let to = into.lerp(mouth, sup.spoon);
    let along = (to - right).normalize_or(Vec3::NEG_X);
    // Level, so as not to lose any.
    let up = (Vec3::Y - along * along.y).normalize_or(Vec3::NEG_Z);
    let lie = Quat::from_mat3(&Mat3::from_cols(up.cross(along), up, along));
    let spoon = Transform::from_translation(right).with_rotation(lie).with_scale(Vec3::splat(h));
    let bite = if sup.loaded { spoon * Transform::from_xyz(0.0, 0.0, SPOON) } else { gone };
    out.extend(DISHES.into_iter().zip([bowl, broth, spoon, bite]));
}

const DISHES: [Bone; 4] = [Bone::Bowl, Bone::Broth, Bone::Spoon, Bone::Spoonful];

/// Give whoever is eating a bowl and a spoon, and take them off them after.
pub fn lay(mut commands: Commands, play: Res<crate::Play>, mut set: Local<bool>, figures: Query<(Entity, &Puppet)>, bones: Query<(Entity, &Bone, &ChildOf)>) {
    let eats = |who: usize| play.game.people.get(who).is_some_and(|p| p.supping().is_some());
    let mut diners = figures.iter().filter(|(_, f)| eats(f.who)).peekable();
    let eating = diners.peek().is_some();
    if !eating && !*set {
        return;
    }
    *set = eating;
    let mut have: Vec<(Entity, Entity)> = bones.iter().filter(|(_, bone, _)| DISHES.contains(bone)).map(|(id, _, of)| (id, of.0)).collect();
    for (root, _) in diners {
        let before = have.len();
        have.retain(|(_, of)| *of != root);
        if have.len() < before {
            continue;
        }
        let models = [model!("bowl.glb"), model!("stew.glb"), model!("spoon.glb"), model!("spoonful.glb")];
        for (bone, model) in DISHES.into_iter().zip(models) {
            commands.spawn((bone, model, Transform::from_scale(Vec3::ZERO), Visibility::Inherited, ChildOf(root)));
        }
    }
    for (id, _) in have {
        commands.entity(id).despawn();
    }
}
