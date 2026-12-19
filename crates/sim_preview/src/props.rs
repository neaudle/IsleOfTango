//! Harbour clutter: bollards, barrels, crates on pallets, net piles, float
//! stacks, fish racks, moored buoys. Placement follows the working waterfront
//! (the pier edge, the service apron, the shed yard), not a random scatter, so
//! a quay reads differently from a house yard. Decor only; nothing here is
//! kernel state. One merged mesh per colour-carrying soup.
use crate::{Feed, infra::Soup, scene::color};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;

fn roll(k: usize, salt: usize) -> f32 {
    (((k * 7919 + salt * 104729) as f32 * 12.9898).sin() * 43758.545)
        .fract()
        .abs()
}

// Reach adds a board layer above the slab (see scene::build).
pub(crate) fn prop_height(reach: bool) -> f32 {
    crate::scene::deck_top() + if reach { 0.051 } else { 0. }
}

pub(crate) fn rack_base(ox: f32) -> Vec3 {
    Vec3::new(ox - 29., prop_height(true), 368.)
}

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    let rgb = |c| color(c).to_linear().to_f32_array();
    let mut s = Soup::default();
    let sea = crate::water::LEVEL;
    for (t, town) in feed
        .data
        .settlements
        .iter()
        .filter(|t| matches!(t.key.as_str(), "reach" | "bay"))
        .enumerate()
    {
        let ox = town.origin_x as f32;
        let deck = prop_height(town.key == "reach");
        if town.key == "reach" {
            // Keep the handles between two rails, behind the walking lane.
            let base = rack_base(ox);
            for side in [-1., 1.] {
                s.boxed(
                    base + Vec3::new(side * 2.9, 0.77, 0.),
                    Vec3::new(0.08, 0.77, 0.2),
                    Quat::IDENTITY,
                    rgb(0x554336),
                );
                s.boxed(
                    base + Vec3::new(0., 1.37, side * 0.14),
                    Vec3::new(2.9, 0.07, 0.05),
                    Quat::IDENTITY,
                    rgb(0xc99a61),
                );
            }
        }
        let edge = crate::scene::PIER_WIDTH / 2.;
        // Bollards and life rings along both pier edges.
        for k in 0..11 {
            for side in [-1., 1.] {
                let p = Vec3::new(ox - 105. + k as f32 * 14., deck, 370. + side * (edge - 0.5));
                s.drum(p, 0.28, 0.65, rgb(0x2b2f35));
                s.drum(p + Vec3::Y * 0.65, 0.36, 0.12, rgb(0x2b2f35));
            }
        }
        for k in [2usize, 6, 9] {
            let p = Vec3::new(
                ox - 105. + k as f32 * 14. + 5.,
                deck + 0.9,
                370. + edge - 0.3,
            );
            s.boxed(
                p,
                Vec3::new(0.45, 0.45, 0.06),
                Quat::IDENTITY,
                rgb(0xd9532f),
            );
            s.boxed(
                p,
                Vec3::new(0.25, 0.25, 0.08),
                Quat::IDENTITY,
                rgb(0xf2f0e6),
            );
            s.beam(
                p - Vec3::Y * 0.45,
                Vec3::new(p.x, deck, p.z),
                0.04,
                rgb(0x2b2f35),
            );
        }
        // Crates on pallets and barrel clusters on the service apron's seaward edge.
        for k in 0..9 {
            let (x, z) = (
                ox + 14. + (k % 3) as f32 * 7.5 + roll(k + t * 9, 1) * 2.,
                384. + (k / 3) as f32 * 3.4 + roll(k + t * 9, 2),
            );
            let yaw = Quat::from_rotation_y(roll(k + t * 9, 3) * 0.5);
            s.boxed(
                Vec3::new(x, 0.22, z),
                Vec3::new(1.5, 0.1, 1.2),
                yaw,
                rgb(0x8c6441),
            );
            let stack = 1 + (roll(k + t * 9, 4) * 3.) as usize;
            for h in 0..stack {
                let c = [0xa17454, 0x7d8c6a, 0xb98a52, 0x5f7480][(k + h) % 4];
                s.boxed(
                    Vec3::new(x, 0.32 + 0.55 + h as f32 * 1.1, z),
                    Vec3::new(1.3, 0.55, 1.0),
                    yaw,
                    rgb(c),
                );
            }
        }
        for g in 0..3 {
            let c0 = Vec3::new(
                ox + 18. + g as f32 * 14.,
                0.1,
                352. + roll(g + t * 3, 7) * 3.,
            );
            for k in 0..4 {
                let a = k as f32 * 1.7 + g as f32;
                s.drum(
                    c0 + Vec3::new(a.cos() * 0.9, 0., a.sin() * 0.9),
                    0.45,
                    1.05,
                    rgb([0x3f6a8a, 0x8a3f2f, 0x4a5a3a][g % 3]),
                );
            }
        }
        // Net piles and orange float stacks beside the boat shed.
        for k in 0..3 {
            let p = Vec3::new(ox + 12. + k as f32 * 5., 0.3, 322. + roll(k + t, 11) * 3.);
            s.boxed(
                p,
                Vec3::new(2.0, 0.3, 1.5),
                Quat::from_rotation_y(k as f32),
                rgb(0x5d6b55),
            );
            for f in 0..4 {
                s.boxed(
                    p + Vec3::new(f as f32 * 0.7 - 1., 0.4, 0.4),
                    Vec3::splat(0.26),
                    Quat::from_euler(EulerRot::XYZ, 0.6, 0.6, 0.),
                    rgb(0xe8762c),
                );
            }
        }
        // A fish-drying rack: two A-frames and a rail hung with pale fillets.
        for r in 0..2 {
            let o = Vec3::new(ox + 26., 0., 334. + r as f32 * 10.);
            for end in [-1., 1.] {
                s.beam(
                    o + Vec3::new(end * 3., 0., -0.6),
                    o + Vec3::new(end * 3., 2.4, 0.),
                    0.07,
                    rgb(0x6c5238),
                );
                s.beam(
                    o + Vec3::new(end * 3., 0., 0.6),
                    o + Vec3::new(end * 3., 2.4, 0.),
                    0.07,
                    rgb(0x6c5238),
                );
            }
            s.beam(
                o + Vec3::new(-3., 2.4, 0.),
                o + Vec3::new(3., 2.4, 0.),
                0.06,
                rgb(0x6c5238),
            );
            for f in 0..9 {
                s.boxed(
                    o + Vec3::new(-2.6 + f as f32 * 0.65, 1.85, 0.),
                    Vec3::new(0.12, 0.5, 0.03),
                    Quat::from_rotation_z(roll(f + r, 5) * 0.2 - 0.1),
                    rgb([0xd8c7a6, 0xc9b48f][f % 2]),
                );
            }
        }
        // Moored buoys on the slip.
        for k in 0..6 {
            let p = Vec3::new(
                ox - 130. + k as f32 * 15.,
                sea + 0.25,
                370. + if k % 2 == 0 { -31. } else { 33. },
            );
            s.drum(
                p - Vec3::Y * 0.2,
                0.5,
                0.9,
                rgb([0xd9532f, 0xf1b851][k % 2]),
            );
            s.beam(p + Vec3::Y * 0.7, p + Vec3::Y * 1.4, 0.04, rgb(0x2b2f35));
        }
    }
    commands.spawn((
        Mesh3d(meshes.add(s.mesh())),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.9,
            ..default()
        })),
        Transform::default(),
        NotShadowCaster,
        NotShadowReceiver,
    ));
}
