// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What somebody put beside the road for whoever comes along it: signposts
//! with a painted board for each way on, marker poles, the rescue hut and
//! its bench.

use crate::scene::{gable, paint, part, srgb};
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use tango_core::world::{Look, Obstacle, Surface, World};

/// Five by seven stencil letters, a row per byte, the way a road gang
/// would cut them.
pub(crate) fn glyph(c: char) -> [u8; 7] {
    match c {
        'A' => [0x0e, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        'B' => [0x1e, 0x11, 0x11, 0x1e, 0x11, 0x11, 0x1e],
        'C' => [0x0e, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0e],
        'D' => [0x1e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1e],
        'E' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x1f],
        'F' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x10],
        'G' => [0x0e, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0f],
        'H' => [0x11, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        'I' => [0x0e, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0e],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0c],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1f],
        'M' => [0x11, 0x1b, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e],
        'P' => [0x1e, 0x11, 0x11, 0x1e, 0x10, 0x10, 0x10],
        'Q' => [0x0e, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0d],
        'R' => [0x1e, 0x11, 0x11, 0x1e, 0x14, 0x12, 0x11],
        'S' => [0x0f, 0x10, 0x10, 0x0e, 0x01, 0x01, 0x1e],
        'T' => [0x1f, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0a, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1b, 0x11],
        'X' => [0x11, 0x11, 0x0a, 0x04, 0x0a, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0a, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1f, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1f],
        '0' => [0x0e, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0e],
        '1' => [0x04, 0x0c, 0x04, 0x04, 0x04, 0x04, 0x0e],
        '2' => [0x0e, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1f],
        '3' => [0x1e, 0x01, 0x01, 0x0e, 0x01, 0x01, 0x1e],
        '4' => [0x02, 0x06, 0x0a, 0x12, 0x1f, 0x02, 0x02],
        '5' => [0x1f, 0x10, 0x1e, 0x01, 0x01, 0x11, 0x0e],
        '6' => [0x06, 0x08, 0x10, 0x1e, 0x11, 0x11, 0x0e],
        '7' => [0x1f, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0e, 0x11, 0x11, 0x0e, 0x11, 0x11, 0x0e],
        '9' => [0x0e, 0x11, 0x11, 0x0f, 0x01, 0x02, 0x0c],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0c, 0x0c],
        ':' => [0x00, 0x0c, 0x0c, 0x00, 0x0c, 0x0c, 0x00],
        '\'' => [0x04, 0x04, 0x08, 0x00, 0x00, 0x00, 0x00],
        '-' => [0x00, 0x00, 0x00, 0x0e, 0x00, 0x00, 0x00],
        '>' => [0x10, 0x18, 0x1c, 0x1e, 0x1c, 0x18, 0x10],
        '<' => [0x01, 0x03, 0x07, 0x0f, 0x07, 0x03, 0x01],
        _ => [0; 7],
    }
}

const MARGIN: u32 = 3;
const TALL: u32 = 7 + MARGIN * 2;
/// Metres of board per painted dot.
pub(crate) const DOT: f32 = 0.0215;

pub(crate) fn board_width(text: &str) -> u32 {
    text.chars().count() as u32 * 6 - 1 + MARGIN * 2 + 2
}

/// A painted board: stencil letters on a flat ground, with a darker rim.
pub(crate) fn board_image(text: &str, ground: u32, ink: u32) -> Image {
    let wide = board_width(text);
    let rgb = |c: u32| [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255];
    let rim = {
        let g = rgb(ground);
        [(g[0] as f32 * 0.62) as u8, (g[1] as f32 * 0.62) as u8, (g[2] as f32 * 0.62) as u8, 255]
    };
    let mut data = Vec::with_capacity((wide * TALL * 4) as usize);
    for y in 0..TALL {
        for x in 0..wide {
            let edge = y == 0 || y == TALL - 1 || x == 0 || x == wide - 1;
            data.extend(if edge { rim } else { rgb(ground) });
        }
    }
    for (k, c) in text.chars().enumerate() {
        let rows = glyph(c);
        for (gy, row) in rows.iter().enumerate() {
            for gx in 0..5u32 {
                if row >> (4 - gx) & 1 == 1 {
                    let (x, y) = (MARGIN + 1 + k as u32 * 6 + gx, MARGIN + gy as u32);
                    let at = ((y * wide + x) * 4) as usize;
                    data[at..at + 4].copy_from_slice(&rgb(ink));
                }
            }
        }
    }
    let mut image = Image::new(Extent3d { width: wide, height: TALL, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    image.sampler = ImageSampler::nearest();
    image
}

/// One face of a board in the xy plane from `x0` to `x1`, `tall` high,
/// facing +z or (turned) -z, lettered so it reads left to right from the
/// side it faces.
pub(crate) fn face(x0: f32, x1: f32, tall: f32, z: f32, turned: bool) -> Mesh {
    let (t, b) = (tall * 0.5, -tall * 0.5);
    let (positions, uvs, n) = if turned {
        (vec![[x1, b, z], [x0, b, z], [x0, t, z], [x1, t, z]], vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]], [0.0, 0.0, -1.0])
    } else {
        (vec![[x0, b, z], [x1, b, z], [x1, t, z], [x0, t, z]], vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]], [0.0, 0.0, 1.0])
    };
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![n; 4])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]))
}

/// What a board says: the place, and kilometres by road.
pub fn legend(world: &World, place: usize, metres: f32) -> String {
    format!("{} {:.1}", world.places[place].name.to_uppercase(), metres / 1000.0)
}

/// Draws the roadside things. Returns false for anything that is not one.
pub fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, world: &World, root: Entity, ob: &Obstacle) -> bool {
    let h = ob.half;
    let block = |x: f32, y: f32, z: f32| Mesh::from(Cuboid::new(x, y, z));
    match ob.look {
        Look::Signpost => {
            let wood = paint(materials, 0x6b5a48, 0.9);
            part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, h.z * 2.0), wood.clone(), Transform::IDENTITY);
            part(commands, meshes, root, block(0.2, 0.05, 0.2), paint(materials, 0x3a3d40, 0.6), Transform::from_xyz(0.0, h.y + 0.025, 0.0));
            let Some(sign) = world.signs.get(ob.tint as usize) else {
                return true;
            };
            for (k, f) in sign.fingers.iter().enumerate() {
                // The board says what the going is like: cream for the
                // made road, ochre for gravel, rust for a rough track.
                let (ground, ink) = match f.kind {
                    Surface::Asphalt => (0xeee8d5, 0x23262b),
                    Surface::Gravel => (0xdcae2e, 0x23262b),
                    _ => (0x7b3f24, 0xf0e6cf),
                };
                let text = legend(world, f.place, f.metres);
                let (front, back) = (format!("{text} >"), format!("< {text}"));
                let long = board_width(&front) as f32 * DOT;
                let tall = TALL as f32 * DOT;
                let arm = commands
                    .spawn((
                        Transform::from_xyz(0.0, h.y - 0.22 - k as f32 * (tall + 0.05), 0.0).with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2 - f.heading)),
                        Visibility::Visible,
                        ChildOf(root),
                    ))
                    .id();
                part(commands, meshes, arm, block(long, tall, 0.04), paint(materials, ground, 0.8), Transform::from_xyz(0.1 + long * 0.5, 0.0, 0.0));
                for (words, turned) in [(front, false), (back, true)] {
                    let lettered = materials.add(StandardMaterial { base_color_texture: Some(images.add(board_image(&words, ground, ink))), perceptual_roughness: 0.8, ..default() });
                    part(commands, meshes, arm, face(0.1, 0.1 + long, tall, if turned { -0.0215 } else { 0.0215 }, turned), lettered, Transform::IDENTITY);
                }
            }
        }
        Look::Timetable => {
            // Two posts and a cream board: the boat's times from this slip.
            let wood = paint(materials, 0x6b5a48, 0.9);
            for sx in [-1.0, 1.0] {
                part(commands, meshes, root, block(0.08, h.y * 2.0, 0.08), wood.clone(), Transform::from_xyz(sx * (h.x - 0.04), 0.0, 0.0));
            }
            let east = ob.tint == 1;
            let times: Vec<String> = tango_core::ferry::SAILINGS.iter().map(|w| tango_core::ferry::hhmm(w + if east { tango_core::ferry::TURNAROUND } else { 0.0 }).replace(':', ".")).collect();
            let lines = ["FERRY".to_string(), format!("{} {}", times[0], times[1]), format!("{} {}", times[2], times[3])];
            let dot = 0.013;
            let tall = TALL as f32 * dot;
            for (k, words) in lines.iter().enumerate() {
                let (ground, ink) = if k == 0 { (0x1f3550, 0xf0e6cf) } else { (0xeee8d5, 0x23262b) };
                let long = board_width(words) as f32 * dot;
                let y = h.y - 0.2 - k as f32 * (tall + 0.02);
                part(commands, meshes, root, block(h.x * 2.0 - 0.1, tall, 0.03), paint(materials, ground, 0.8), Transform::from_xyz(0.0, y, 0.0));
                for turned in [false, true] {
                    let lettered = materials.add(StandardMaterial { base_color_texture: Some(images.add(board_image(words, ground, ink))), perceptual_roughness: 0.8, ..default() });
                    let lane = commands.spawn((Transform::from_xyz(0.0, y, 0.0), Visibility::Visible, ChildOf(root))).id();
                    part(commands, meshes, lane, face(-long * 0.5, long * 0.5, tall, if turned { -0.017 } else { 0.017 }, turned), lettered, Transform::IDENTITY);
                }
            }
        }
        Look::Gauge => {
            // A white staff banded black every ten centimetres from the
            // bed up, with a red top you can find from the far bank.
            part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, h.z * 2.0), paint(materials, 0xe8e4d8, 0.6), Transform::IDENTITY);
            let black = paint(materials, 0x1d1f22, 0.6);
            let bands = (h.y * 2.0 / 0.1).round() as usize;
            for k in (1..bands - 1).step_by(2) {
                part(commands, meshes, root, block(h.x * 2.0 + 0.006, 0.1, h.z * 2.0 + 0.006), black.clone(), Transform::from_xyz(0.0, -h.y + 0.05 + 0.1 * k as f32, 0.0));
            }
            part(commands, meshes, root, block(h.x * 2.0 + 0.03, 0.1, h.z * 2.0 + 0.03), paint(materials, 0xd43a2a, 0.5), Transform::from_xyz(0.0, h.y - 0.05, 0.0));
        }
        Look::Post => {
            part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, h.z * 2.0), paint(materials, 0xd8d2c4, 0.7), Transform::IDENTITY);
            part(commands, meshes, root, block(h.x * 2.0 + 0.012, 0.16, h.z * 2.0 + 0.012), paint(materials, if ob.tint == 0 { 0xeb792a } else { 0x23262b }, 0.5), Transform::from_xyz(0.0, h.y - 0.14, 0.0));
        }
        Look::Hut => {
            // Red oxide boards, a tin roof, a stovepipe and a lamp left on.
            let wall_h = 2.3;
            let floor = h.y - wall_h;
            part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, h.z * 2.0), paint(materials, 0x9b3a2e, 0.9), Transform::IDENTITY);
            part(commands, meshes, root, block(h.x * 2.0 + 0.14, 0.5, h.z * 2.0 + 0.14), paint(materials, 0x5c5852, 0.95), Transform::from_xyz(0.0, floor - 0.2, 0.0));
            part(commands, meshes, root, gable(h.x + 0.4, h.z + 0.5, h.x * 0.55), paint(materials, 0x59646a, 0.55), Transform::from_xyz(0.0, h.y, 0.0));
            let trim = paint(materials, 0xe9e4d6, 0.8);
            let dark = paint(materials, 0x1c2024, 0.4);
            part(commands, meshes, root, block(1.02, 2.02, 0.06), trim.clone(), Transform::from_xyz(-0.6, floor + 1.0, h.z));
            part(commands, meshes, root, block(0.88, 1.9, 0.09), paint(materials, 0x2e5a4a, 0.7), Transform::from_xyz(-0.6, floor + 0.96, h.z));
            part(commands, meshes, root, block(0.95, 0.8, 0.06), trim.clone(), Transform::from_xyz(1.05, floor + 1.45, h.z));
            let glow = materials.add(StandardMaterial { base_color: srgb(0xf0c070), emissive: LinearRgba::rgb(2.4, 1.3, 0.4), ..default() });
            part(commands, meshes, root, block(0.75, 0.6, 0.09), glow.clone(), Transform::from_xyz(1.05, floor + 1.45, h.z));
            part(commands, meshes, root, block(0.05, 0.6, 0.1), trim.clone(), Transform::from_xyz(1.05, floor + 1.45, h.z));
            // The lamp over the door, and a white cross board for a rescue hut.
            part(commands, meshes, root, block(0.16, 0.14, 0.16), glow, Transform::from_xyz(-0.6, floor + 2.14, h.z + 0.1));
            part(commands, meshes, root, block(0.5, 0.16, 0.05), trim.clone(), Transform::from_xyz(0.0, h.y + h.x * 0.2, h.z + 0.02));
            part(commands, meshes, root, block(0.16, 0.5, 0.05), trim, Transform::from_xyz(0.0, h.y + h.x * 0.2, h.z + 0.02));
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.09, 1.3)), dark, Transform::from_xyz(h.x * 0.45, h.y + h.x * 0.5, -h.z * 0.3));
            // Firewood stacked under the eave.
            let log = paint(materials, 0x8a6a45, 0.95);
            for (row, n) in [(0, 5), (1, 4), (2, 3)] {
                for i in 0..n {
                    part(
                        commands,
                        meshes,
                        root,
                        Mesh::from(Cylinder::new(0.09, 0.6)),
                        log.clone(),
                        Transform::from_xyz(h.x + 0.32, floor + 0.09 + row as f32 * 0.16, -0.5 + (i as f32 + row as f32 * 0.5) * 0.19).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                    );
                }
            }
        }
        Look::Shelter => {
            // Tarred boards for the back, half-height cheeks to break the
            // wind, two posts, and a turf roof sloping back off the front.
            let (tar, wood) = (paint(materials, 0x4a4038, 0.95), paint(materials, 0x8a7a62, 0.9));
            let (turf, trim) = (paint(materials, 0x6a7a42, 1.0), paint(materials, 0xeee8d5, 0.8));
            // The ground is this far under the top of the wall.
            let (deep, top, tall) = (1.75, h.y, 2.3);
            let boards = 9;
            let wide = h.x * 2.0 / boards as f32;
            for k in 0..boards {
                let x = -h.x + wide * (k as f32 + 0.5);
                let proud = if k % 2 == 0 { 0.0 } else { 0.015 };
                part(commands, meshes, root, block(wide - 0.012, h.y * 2.0, h.z * 1.4), tar.clone(), Transform::from_xyz(x, 0.0, proud));
            }
            for sx in [-1.0, 1.0] {
                let x = sx * (h.x - 0.03);
                part(commands, meshes, root, block(0.05, 1.35, 1.0), tar.clone(), Transform::from_xyz(x, top - tall + 0.6, 0.53));
                part(commands, meshes, root, block(0.07, 0.06, 1.06), trim.clone(), Transform::from_xyz(x, top - tall + 1.3, 0.55));
                part(commands, meshes, root, block(0.09, tall + 0.6, 0.09), wood.clone(), Transform::from_xyz(x, top - 0.5 * tall - 0.05, deep - 0.2));
            }
            part(commands, meshes, root, block(h.x * 2.0, 0.1, 0.09), wood.clone(), Transform::from_xyz(0.0, top + 0.2, deep - 0.2));
            let slope = Quat::from_rotation_x(-0.13);
            let middle = 0.5 * deep - 0.05;
            part(commands, meshes, root, block(h.x * 2.0 + 0.4, 0.06, deep + 0.5), wood, Transform::from_xyz(0.0, top + 0.16, middle).with_rotation(slope));
            part(commands, meshes, root, block(h.x * 2.0 + 0.34, 0.1, deep + 0.44), turf, Transform::from_xyz(0.0, top + 0.24, middle).with_rotation(slope));
            part(commands, meshes, root, block(h.x * 2.0 + 0.42, 0.16, 0.04), trim, Transform::from_xyz(0.0, top + 0.33, middle + 0.5 * deep + 0.25).with_rotation(slope));
        }
        Look::Bench => {
            let wood = paint(materials, 0x8a7a62, 0.9);
            let seat = h.y - 0.05;
            part(commands, meshes, root, block(h.x * 2.0, 0.06, h.z * 2.0), wood.clone(), Transform::from_xyz(0.0, seat, 0.0));
            // The ones round a fire have no back, for the sake of tails.
            let backed = ob.tint == 0;
            if backed {
                part(commands, meshes, root, block(h.x * 2.0, 0.3, 0.05), wood.clone(), Transform::from_xyz(0.0, seat + 0.42, -h.z + 0.02).with_rotation(Quat::from_rotation_x(-0.15)));
            }
            for sx in [-1.0, 1.0] {
                part(commands, meshes, root, block(0.08, h.y * 2.0, h.z * 2.0), paint(materials, 0x5c5852, 0.95), Transform::from_xyz(sx * (h.x - 0.12), -0.03, 0.0));
                if backed {
                    part(commands, meshes, root, block(0.06, 0.5, 0.06), wood.clone(), Transform::from_xyz(sx * (h.x - 0.12), seat + 0.25, -h.z + 0.03));
                }
            }
        }
        _ => return false,
    }
    true
}
