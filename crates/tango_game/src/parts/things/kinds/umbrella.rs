// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An umbrella: eight panels of waxed cloth on eight ribs, a wooden shaft
//! and a crook to hang it up by. The cloth goes up, comes down, and in the wrong wind goes
//! inside out (see `tango_core::canopy`).

use super::*;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use std::f32::consts::{PI, TAU};
use tango_core::canopy::{self, CROWN, HANDLE, RIM, SPAN};

pub struct View;

/// How far the rim hangs below the crown, m.
const DROP: f32 = CROWN - RIM;
const RIBS: usize = 8;

/// Its cloth, hung from the top of the shaft.
#[derive(Component)]
struct Canopy {
    /// This is how it looks inside out.
    turned: bool,
}

/// What its cloth is made of, and how much of it there is to see.
#[derive(Component)]
struct Sheer {
    item: usize,
    cloth: [Handle<StandardMaterial>; 3],
    shows: f32,
}

/// How much is left of cloth that hangs between the driver and the way ahead.
const SHEER: f32 = 0.22;

/// Its two colours, which are the depot's, and that of its patch.
const CLOTH: [u32; 3] = [0xf08a24, 0xf4ead2, 0x2f6f8f];

/// How far down the cloth is, `r` of the way out to the rim.
fn dome(r: f32) -> f32 {
    -DROP * (0.35 * r + 0.65 * r * r)
}

/// Every other panel, stretched between ribs so that its edge is cut in, or
/// with `patch` only the square of something else sewn on to one of them.
fn panels(from: usize, patch: bool, turned: bool) -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let way = if turned { -1.35 } else { 1.0 };
    const N: usize = 6;
    let (inner, outer, left, right) = if patch { (0.42, 0.74, 0.22, 0.7) } else { (0.0, 1.0, 0.0, 1.0) };
    let point = |k: usize, r: f32, across: f32| {
        let a = (k as f32 + across) * TAU / RIBS as f32;
        // The cloth sags in between ribs, and its hem is cut to a curve.
        let slack = (across * PI).sin();
        let out = r * SPAN * (1.0 - 0.09 * slack * r);
        let proud = if patch { 0.004 } else { 0.0 };
        Vec3::new(a.sin() * out, dome(r) * way - 0.022 * slack * r * way + proud, a.cos() * out)
    };
    let step = if patch { RIBS } else { 2 };
    for k in (from..RIBS).step_by(step) {
        let base = positions.len() as u32;
        for i in 0..=N {
            for j in 0..=N {
                let r = inner + (outer - inner) * i as f32 / N as f32;
                let across = left + (right - left) * j as f32 / N as f32;
                let e = 0.02;
                let r0 = r.max(e);
                let out = point(k, r0 + e, across) - point(k, r0 - e, across);
                let round = point(k, r0, across + e) - point(k, r0, across - e);
                positions.push(point(k, r, across).to_array());
                normals.push(out.cross(round).normalize_or(Vec3::Y).to_array());
            }
        }
        let row = N as u32 + 1;
        for i in 0..N as u32 {
            for j in 0..N as u32 {
                let q = base + i * row + j;
                indices.extend([q, q + row, q + row + 1, q, q + row + 1, q + 1]);
            }
        }
    }
    // Whichever way round that came out, the outside is the side the sky is.
    if normals.iter().map(|n| n[1]).sum::<f32>() < 0.0 {
        normals.iter_mut().for_each(|n| *n = n.map(|v| -v));
    }
    let up = |t: &[u32]| {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(positions[i as usize]));
        (b - a).cross(c - a).y
    };
    if indices.chunks(3).map(up).sum::<f32>() < 0.0 {
        indices.chunks_mut(3).for_each(|t| t.swap(1, 2));
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(Indices::U32(indices))
}

/// The eight ribs, just under the cloth, with a bead on the end of each.
fn ribs(turned: bool) -> Mesh {
    let way = if turned { -1.35 } else { 1.0 };
    let mut all: Option<Mesh> = None;
    let mut add = |mesh: Mesh| match &mut all {
        Some(whole) => whole.merge(&mesh).expect("ribs share a layout"),
        None => all = Some(mesh),
    };
    for k in 0..RIBS {
        let round = Quat::from_rotation_y(k as f32 * TAU / RIBS as f32);
        let at = |r: f32| round * Vec3::new(0.0, dome(r) * way - 0.006, r * SPAN);
        for (a, b) in [(0.0, 0.5), (0.5, 1.01)] {
            let (a, b) = (at(a), at(b));
            add(Mesh::from(Cylinder::new(0.0045, a.distance(b))).transformed_by(Transform::from_translation((a + b) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, (b - a).normalize()))));
        }
        add(Mesh::from(Sphere::new(0.01).mesh().uv(8, 6)).transformed_by(Transform::from_translation(at(1.01))));
    }
    all.expect("there are eight")
}

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let wood = paint(materials, 0x8a5c36, 0.6);
        let brass = paint(materials, 0xb08a4a, 0.45);
        // The crook turns up at the bottom and comes back beside the shaft.
        let bend = 0.045;
        let low = -HANDLE + bend;
        let length = CROWN + 0.05 - low;
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.011, length)), wood.clone(), Transform::from_xyz(0.0, low + length * 0.5, 0.0));
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.016, 0.13)), wood.clone(), Transform::from_xyz(0.0, low + 0.065, 0.0));
        let crook = Torus { minor_radius: 0.016, major_radius: bend }.mesh().angle_range(0.0..=PI).build();
        part(commands, meshes, root, crook, wood.clone(), Transform::from_xyz(bend, low, 0.0).with_rotation(Quat::from_rotation_x(PI * 0.5)));
        part(commands, meshes, root, Mesh::from(Sphere::new(0.018)), wood, Transform::from_xyz(bend * 2.0, low, 0.0));
        part(commands, meshes, root, Mesh::from(Cone { radius: 0.012, height: 0.05 }), brass.clone(), Transform::from_xyz(0.0, CROWN + 0.07, 0.0));

        let colours = CLOTH.map(|hex| materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: 0.72, double_sided: true, cull_mode: None, ..default() }));
        commands.entity(root).insert(Sheer { item: thing.index, cloth: colours.clone(), shows: 1.0 });
        // The panel the patch is on.
        let sewn = thing.tag.bytes().map(usize::from).sum::<usize>() % RIBS;
        for turned in [false, true] {
            let canopy = commands.spawn((Canopy { turned }, Transform::from_xyz(0.0, CROWN, 0.0), Visibility::Hidden)).id();
            commands.entity(root).add_child(canopy);
            for (n, colour) in colours.iter().enumerate() {
                let mesh = if n == 2 { panels(sewn, true, turned) } else { panels(n, false, turned) };
                part(commands, meshes, canopy, mesh, colour.clone(), Transform::IDENTITY);
            }
            part(commands, meshes, canopy, ribs(turned), brass.clone(), Transform::IDENTITY);
        }
    }

    fn plugin(app: &mut App) {
        app.add_systems(Update, (open.after(super::follow), see_through).in_set(crate::Stage::Show));
    }
}

/// The one in Chompy's mouth streams back between the driver and the road, so they
/// can see through it from there while going along. Nobody else can.
fn see_through(play: Res<crate::Play>, time: Res<Time>, mut all: Query<&mut Sheer>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let game = &play.game;
    let hides = game.has_umbrella().filter(|_| game.canopy.cloth().0 > 0.3).filter(|&i| {
        let (eye, forward) = play.view;
        let to = game.items[i].pos + game.items[i].rot * Vec3::Y * RIM - eye;
        play.at_the_wheel() && play.shot.is_none() && game.rover.speed().abs() > 1.0 && to.length() < 6.0 && to.angle_between(forward) < 0.6
    });
    for mut s in &mut all {
        let want = if hides == Some(s.item) { SHEER } else { 1.0 };
        if s.shows == want {
            continue;
        }
        let by = 2.5 * time.delta_secs();
        s.shows += (want - s.shows).clamp(-by, by);
        for cloth in &s.cloth {
            if let Some(m) = materials.get_mut(cloth) {
                m.base_color.set_alpha(s.shows);
                m.alpha_mode = if s.shows < 1.0 { AlphaMode::Blend } else { AlphaMode::Opaque };
            }
        }
    }
}

/// Put it up, take it down and turn it out.
fn open(play: Res<crate::Play>, mut roots: Query<(&ItemView, &mut Transform), Without<Canopy>>, mut canopies: Query<(&Canopy, &mut Transform, &mut Visibility)>) {
    let game = &play.game;
    for (c, mut t, mut seen) in &mut canopies {
        let (up, flip) = game.canopy.cloth();
        let up = up * up * (3.0 - 2.0 * up);
        // Flat halfway through, one way or the other.
        let over = 1.0 - 2.0 * flip;
        let bulge = if c.turned { -over } else { over }.max(0.06);
        let width = 0.11 + 0.89 * up;
        let deep = (3.0 - 2.0 * up) * bulge;
        t.settle(Transform::from_xyz(0.0, CROWN, 0.0).with_scale(Vec3::new(width, deep, width)));
        seen.set_if_neq(if c.turned == (flip > 0.5) { Visibility::Inherited } else { Visibility::Hidden });
    }
    // Shut, its length lies along another of the thing's own axes.
    for (view, mut t) in &mut roots {
        if game.items.get(view.0).is_some_and(canopy::furled) {
            let (rot, scale) = (t.rotation, t.scale);
            t.settle(Transform { translation: t.translation + rot * canopy::SLID, rotation: rot * canopy::laid(), scale });
        }
    }
}
