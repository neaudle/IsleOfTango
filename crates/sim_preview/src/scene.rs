use super::*;
use std::collections::HashMap;
#[derive(Component)]
pub struct Part {
    pub room: usize,
    pub roof: bool,
    pub wall: bool,
}
#[derive(Component)]
pub struct Figure(pub usize);
#[derive(Component)]
pub struct Limb(pub usize, pub f32);
pub fn chair(obj: &sim_core::Object, slot: usize) -> Vec3 {
    let [x, y] = obj.chair(slot).expect("physical dining seat");
    Vec3::new(x as f32, 0., y as f32)
}
pub fn center(r: &sim_core::Room) -> Vec3 {
    Vec3::new(r.x as f32, r.z as f32, r.y as f32)
}
pub fn world([x, y, z]: sim_core::Waypoint) -> Vec3 {
    Vec3::new(x as f32, z as f32, y as f32)
}
pub fn facing(d: &sim_core::Content, j: usize) -> Quat {
    Quat::from_rotation_y(d.yaw(j) as f32)
}
const SEA: u32 = 0x245464;
const WOOD: u32 = 0xa17454;
const CREAM: u32 = 0xf2dec0;
const SLATE: u32 = 0x354959;
const PAINT: [u32; 6] = [0xb95740, 0xf1b851, 0x4d8686, 0x66849b, 0x973f39, 0xd9cfb5];
pub fn color(c: u32) -> Color {
    Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    let d = &feed.data;
    commands.spawn((
        Camera3d::default(),
        Projection::Orthographic(OrthographicProjection {
            near: -3000.,
            far: 5000.,
            ..OrthographicProjection::default_3d()
        }),
        Transform::from_xyz(500., 750., 850.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(GlobalAmbientLight {
        color: color(0xe3f1ff),
        brightness: 310.,
        ..default()
    });
    commands.spawn((
        DirectionalLight {
            illuminance: 6100.,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(-400., 660., 300.).looking_at(Vec3::ZERO, Vec3::Y),
        bevy::light::CascadeShadowConfigBuilder {
            first_cascade_far_bound: 80.,
            maximum_distance: 1900.,
            ..default()
        }
        .build(),
    ));
    let cube = meshes.add(Cuboid::default());
    let rock = meshes.add(Sphere::new(0.5).mesh().ico(1).unwrap());
    let pine = meshes.add(Cone::new(0.5, 1.0));
    let body = meshes.add(Capsule3d::new(0.29, 0.53));
    let mut palette = HashMap::new();
    let mut mat = |c| {
        palette
            .entry(c)
            .or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: color(c),
                    perceptual_roughness: 0.87,
                    ..default()
                })
            })
            .clone()
    };
    let mut make = |mesh: &Handle<Mesh>, c, u: Vec3, q: Quat, size: Vec3, part: Option<Part>| {
        let mut ent = commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat(c)),
            Transform {
                translation: u,
                rotation: q,
                scale: size,
            },
        ));
        if let Some(p) = part {
            ent.insert(p);
        }
    };
    let id = Quat::IDENTITY;
    for town in &d.settlements {
        let x = town.origin_x as f32;
        let coast = d.shore_x as f32 + x;
        make(
            &cube,
            SEA,
            Vec3::new(x, -3.2, 380.),
            id,
            Vec3::new(3600., 1., 3100.),
            None,
        );
        make(
            &cube,
            0x7d7966,
            Vec3::new(coast + 600., -8., 390.),
            id,
            Vec3::new(1200., 15., 1150.),
            None,
        );
        make(
            &cube,
            0x728769,
            Vec3::new(coast + 606., -0.42, 390.),
            id,
            Vec3::new(1188., 0.74, 1138.),
            None,
        );
        for k in 0..112 {
            if (53..=55).contains(&k) {
                continue;
            }
            let t = k as f32;
            let z = t * 10. - 170.;
            let b = (t * 0.14).sin();
            make(
                &rock,
                if k % 3 == 0 { 0x596765 } else { 0x717666 },
                Vec3::new(coast - 4. + b * 10., -3., z),
                id,
                Vec3::new(20. + (k % 11) as f32, 6. + 4. * b, 13. + (k % 9) as f32),
                None,
            );
            make(
                &cube,
                0x6b9393,
                Vec3::new(coast - 36. + b * 13. - (k * 73 % 361) as f32, -2.67, z),
                id,
                Vec3::new(3., 0.12, 6. + b * 5.),
                None,
            );
        }
        for k in 0..18 {
            let t = k as f32;
            let h = 85. + 45. * (t * 2.).sin();
            let pos = if k < 11 {
                Vec3::new(x + 1090., -6., t * 105. - 140.)
            } else {
                Vec3::new(x + (t - 11.) * 170., -20., -124.)
            };
            make(
                &rock,
                if k % 2 == 0 { 0x66775b } else { 0x717f62 },
                pos,
                id,
                Vec3::new(330., h * 2., 290.),
                None,
            );
        }
        for k in 0..390 {
            let p = Vec3::new(
                x + 15. + (k * 281 % 961) as f32,
                0.,
                (k * k * 7 % 983) as f32 - 85.,
            );
            if d.rooms.iter().any(|r| {
                let a = center(r);
                let v = center(&d.rooms[r.parent]) - a;
                p.distance(a) < 32.
                    || p.distance(
                        a + v * ((p - a).dot(v) / v.length_squared().max(1.)).clamp(0., 1.),
                    ) < 8.
            }) {
                continue;
            }
            let h = 3. + (k % 9) as f32;
            make(
                &pine,
                [0x435f51, 0x4d705c, 0x627a51][k % 3],
                p + Vec3::Y * h * 0.48,
                id,
                Vec3::new(h * 0.69, h, h * 0.69),
                None,
            );
            make(
                &rock,
                0x70834b,
                p + Vec3::X * 6.,
                id,
                Vec3::new(7., 4., 5.),
                None,
            );
        }
        // Waterfront service apron and mooring equipment. Decorative only.
        let yard = Vec3::new(x + 40., 0., 370.);
        make(&cube, 0x687474, yard, id, Vec3::new(54., 0.13, 51.), None);
        for k in 0..6 {
            let offset = Vec3::new(20., 1.35, k as f32 * 3.7 - 8.);
            make(
                &cube,
                PAINT[k % 6],
                yard + offset,
                id,
                Vec3::new(9., 2.6, 3.),
                None,
            );
            for t in 0..6 {
                make(
                    &cube,
                    SLATE,
                    yard + offset + Vec3::new(t as f32 * 1.5 - 4., 1.34, 0.),
                    id,
                    Vec3::new(0.08, 0.12, 3.),
                    None,
                );
            }
        }
        for sign in [-1., 1.] {
            let foot = Vec3::new(x - 4., 0., 370. + sign * 12.);
            make(
                &cube,
                0xd89837,
                foot + Vec3::Y * 7.,
                id,
                Vec3::new(1.7, 14., 1.7),
                None,
            );
            make(
                &cube,
                0xd89837,
                foot + Vec3::new(-6., 14., 0.),
                Quat::from_rotation_z(-0.12),
                Vec3::new(22., 1.4, 1.6),
                None,
            );
            make(
                &cube,
                SLATE,
                foot + Vec3::new(-16., 11., 0.),
                id,
                Vec3::new(0.19, 8., 0.19),
                None,
            );
            make(
                &cube,
                CREAM,
                foot + Vec3::Y * 12.,
                id,
                Vec3::new(3., 2.8, 3.),
                None,
            );
        }
        let pier = Vec3::new(x - 34., -0.26, 370.);
        make(&cube, WOOD, pier, id, Vec3::new(158., 0.8, 14.), None);
        for t in 0..9 {
            for sign in [-1., 1.] {
                make(
                    &cube,
                    SLATE,
                    pier + Vec3::new(t as f32 * 11. - 75., -1., 7. * sign),
                    id,
                    Vec3::new(1.6, 6., 1.6),
                    None,
                );
            }
        }
        for k in 0..4 {
            let p = pier
                + Vec3::new(
                    -62. + 18. * k as f32,
                    -1.8,
                    if k % 2 == 0 { 14. } else { -14. },
                );
            make(&cube, PAINT[k], p, id, Vec3::new(15., 2.3, 5.), None);
            make(
                &cube,
                CREAM,
                p + Vec3::Y * 2.,
                id,
                Vec3::new(7., 2.5, 4.),
                None,
            );
        }
    }
    for (j, r) in d.rooms.iter().enumerate() {
        let base = center(r);
        let road = world(d.door(j).unwrap_or(d.anchor(j)));
        let v = world(d.anchor(r.parent)) - road;
        let q = facing(d, j);
        if d.district(j) == d.district(r.parent) && v.length() > 0. && r.z == 0. {
            make(
                &cube,
                0xbaa989,
                road + v * 0.5 - Vec3::Y * 0.02,
                Quat::from_rotation_y(v.x.atan2(v.z)),
                Vec3::new(
                    if r.rule() == sim_core::Entry::Household {
                        3.
                    } else {
                        6.
                    },
                    0.12,
                    v.length(),
                ),
                None,
            )
        }
        if r.building == "outside" {
            continue;
        }
        let w = r.width as f32;
        let l = r.depth as f32;
        let paint = PAINT[j % 6];
        let mut block = |c, x, y, z, a, b, f, rot, roof, wall| {
            make(
                &cube,
                c,
                base + q * Vec3::new(x, y, z),
                q * Quat::from_rotation_z(rot),
                Vec3::new(a, b, f),
                Some(Part {
                    room: j,
                    roof,
                    wall,
                }),
            )
        };
        let tall = d.people.iter().any(|p| p.machine.is_some() && p.home == j);
        let h = if tall { 10. } else { 3.8 };
        let duplex = d.rooms.iter().any(|o| o.parent == j && o.z > r.z);
        if r.z == 0. {
            block(
                0x596069,
                0.,
                -0.28,
                0.,
                w + 1.,
                0.7,
                l + 1.,
                0.,
                false,
                false,
            )
        }
        if r.z > 0. {
            for sign in [-1., 1.] {
                block(
                    0xcfa978,
                    sign * (w + 2.4) / 4.,
                    0.11,
                    0.,
                    (w - 2.4) / 2.,
                    0.15,
                    l,
                    0.,
                    false,
                    false,
                );
                block(
                    0xcfa978,
                    0.,
                    0.11,
                    sign * (l + 8.) / 4.,
                    2.4,
                    0.15,
                    (l - 8.) / 2.,
                    0.,
                    false,
                    false,
                );
            }
        } else {
            block(0xcfa978, 0., 0.11, 0., w, 0.15, l, 0., false, false);
        }
        if r.outdoor {
            for sign in [-1., 1.] {
                for t in [-1., 1.] {
                    block(
                        SLATE,
                        sign * (w / 2. - 0.5),
                        h / 2.,
                        t * (l / 2. - 0.5),
                        0.7,
                        h,
                        0.7,
                        0.,
                        false,
                        false,
                    )
                }
            }
        } else {
            block(paint, 0., h / 2., -l / 2., w, h, 0.36, 0., false, true);
            let gap = if d.door(j).is_none() {
                0.
            } else if tall {
                12.
            } else {
                3.
            };
            let offset = r.door_x as f32;
            for sign in [-1., 1.] {
                block(
                    paint,
                    sign * (w + gap) / 4. + offset / 2.,
                    h / 2.,
                    l / 2.,
                    (w - gap) / 2. - sign * offset,
                    h,
                    0.35,
                    0.,
                    false,
                    true,
                );
                block(paint, sign * w / 2., h / 2., 0., 0.4, h, l, 0., false, true);
                if gap > 0. {
                    block(
                        CREAM,
                        offset + sign * gap / 2.,
                        h / 2.,
                        l / 2.,
                        0.3,
                        h,
                        0.55,
                        0.,
                        false,
                        true,
                    );
                }
                for z in [-1., 1.] {
                    block(
                        CREAM,
                        sign * w * 0.32,
                        2.,
                        z * (l / 2. + 0.21),
                        3.5,
                        1.9,
                        0.11,
                        0.,
                        false,
                        true,
                    );
                    block(
                        0x365362,
                        sign * w * 0.32,
                        2.,
                        z * (l / 2. + 0.29),
                        3.1,
                        1.55,
                        0.1,
                        0.,
                        false,
                        true,
                    );
                }
                if !duplex {
                    block(
                        if j % 3 == 1 { 0x923f32 } else { SLATE },
                        sign * w * 0.25,
                        h + w * 0.052,
                        0.,
                        w * 0.54,
                        0.38,
                        l + 1.2,
                        -sign * 0.21,
                        true,
                        false,
                    )
                }
            }
            if gap > 0. {
                block(
                    WOOD,
                    offset - gap / 2. + 0.12,
                    1.45,
                    l / 2. - 1.3,
                    0.15,
                    2.8,
                    2.7,
                    0.,
                    false,
                    true,
                );
            }
            if !r.beds.is_empty() {
                for &[x, y] in &r.beds {
                    let (x, z) = (x as f32, y as f32);
                    block(WOOD, x, 0.45, z, 2., 0.52, 3.5, 0., false, false);
                    block(0xe8decb, x, 0.78, z, 1.9, 0.25, 3.4, 0., false, false);
                    block(
                        0x43727c,
                        x,
                        0.94,
                        z + 0.45,
                        1.94,
                        0.12,
                        2.45,
                        0.,
                        false,
                        false,
                    );
                    block(CREAM, x, 1.01, z - 1.05, 1.44, 0.21, 0.68, 0., false, false);
                    block(WOOD, x, 1., z - 1.72, 2., 1.35, 0.12, 0., false, false);
                }
            } else {
                block(
                    CREAM,
                    w * 0.31,
                    1.65,
                    -l * 0.37,
                    w * 0.35,
                    3.2,
                    0.2,
                    0.,
                    false,
                    true,
                );
                block(
                    WOOD,
                    -w * 0.26,
                    0.66,
                    -l * 0.38,
                    4.,
                    1.,
                    1.7,
                    0.,
                    false,
                    false,
                );
                block(
                    if r.rule() == sim_core::Entry::Household {
                        0x718c9d
                    } else {
                        CREAM
                    },
                    -w * 0.26,
                    1.21,
                    -l * 0.38,
                    3.9,
                    0.2,
                    1.65,
                    0.,
                    false,
                    false,
                );
            }
            if let Some(obj) = d.objects.iter().find(|o| o.room == j) {
                block(0xd48446, 8., 0.78, 6., 9., 1.3, 1.4, 0., false, false);
                for k in 0..obj.slots {
                    let s = chair(obj, k);
                    block(0x486472, s.x, 0.46, s.z, 0.84, 0.56, 0.81, 0., false, false);
                    if k % 6 == 0 {
                        block(
                            0x775342,
                            s.x + 1.7,
                            0.65,
                            s.z + 1.35,
                            4.6,
                            0.96,
                            1.25,
                            0.,
                            false,
                            false,
                        );
                        block(
                            CREAM,
                            s.x + 1.7,
                            1.15,
                            s.z + 1.35,
                            5.3,
                            0.18,
                            1.6,
                            0.,
                            false,
                            false,
                        );
                    }
                }
            }
        }
        if duplex {
            for k in 0..16 {
                let a = k as f32;
                block(
                    WOOD,
                    0.,
                    0.125 + a * 0.25,
                    4. - a * 0.5,
                    2.,
                    0.25,
                    0.54,
                    0.,
                    false,
                    false,
                )
            }
        }
    }
    drop(make);
    for p in &d.people {
        let raven = p
            .machine
            .as_ref()
            .is_some_and(|m| m.platform.contains("Sunbeam"));
        if raven {
            let mut unit = commands.spawn((
                Figure(p.id),
                Transform::from_scale(Vec3::splat(5.)),
                Visibility::default(),
            ));
            unit.with_children(|c| {
                let mut armor =
                    |mesh: &Handle<Mesh>, color, xyz: [f32; 3], size: [f32; 3], pitch, roll| {
                        c.spawn((
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(mat(color)),
                            Transform::from_translation(Vec3::from_array(xyz))
                                .with_rotation(
                                    Quat::from_rotation_z(roll) * Quat::from_rotation_x(pitch),
                                )
                                .with_scale(Vec3::from_array(size)),
                        ));
                    };
                let black = 0x15252d;
                let gun = 0x30404d;
                let light = 0x62e5db;
                armor(&rock, gun, [0., 1.18, 0.], [0.49, 0.73, 0.42], -0.12, 0.);
                armor(&rock, black, [0., 1.54, 0.07], [0.65, 0.54, 0.48], 0.18, 0.);
                armor(&cube, black, [0., 1.86, 0.12], [0.24, 0.5, 0.28], 0.31, 0.);
                armor(&rock, black, [0., 2.1, 0.23], [0.49, 0.43, 0.56], 0., 0.);
                armor(&pine, black, [0., 2.07, 0.59], [0.37, 0.58, 0.29], 1.85, 0.);
                armor(&pine, black, [0., 1.96, 0.8], [0.1, 0.22, 0.14], 2.85, 0.);
                armor(&rock, gun, [0., 0.96, -0.27], [0.39, 0.24, 0.76], -0.54, 0.);
                for f in [-1., 1.] {
                    armor(
                        &rock,
                        light,
                        [f * 0.192, 2.13, 0.36],
                        [0.06, 0.08, 0.17],
                        0.21,
                        0.,
                    );
                    armor(
                        &cube,
                        0xeb9e4c,
                        [f * 0.192, 2.18, 0.34],
                        [0.05, 0.022, 0.2],
                        0.18,
                        0.,
                    );
                    for n in 0..4 {
                        let a = n as f32;
                        let angle = -1.02 - a * 0.41;
                        let x = f * (0.09 + a * 0.044);
                        let y = 2.12 + angle.cos() * 0.36;
                        let z = 0.14 + angle.sin() * 0.36;
                        armor(
                            &rock,
                            if n % 2 == 0 { 0x604a90 } else { 0x443375 },
                            [x, y, z],
                            [0.098, 0.94, 0.158],
                            angle,
                            0.,
                        );
                        for b in [-0.21, 0., 0.21] {
                            armor(
                                &cube,
                                0x9686cc,
                                [x, y + b * angle.cos(), z + b * angle.sin()],
                                [0.094, 0.012, 0.144],
                                angle,
                                0.,
                            );
                        }
                    }
                    armor(&rock, gun, [f * 0.3, 1.57, 0.], [0.26, 0.31, 0.36], 0., 0.);
                    armor(
                        &cube,
                        black,
                        [f * 0.35, 1.34, 0.],
                        [0.13, 0.52, 0.14],
                        -0.2,
                        0.16 * f,
                    );
                    armor(
                        &rock,
                        gun,
                        [f * 0.405, 0.97, 0.15],
                        [0.21, 0.57, 0.22],
                        -0.49,
                        0.,
                    );
                    for digit in 0..3 {
                        armor(
                            &pine,
                            0x503683,
                            [f * 0.405 + (digit as f32 - 1.) * 0.066, 0.7, 0.31],
                            [0.077, 0.28, 0.088],
                            2.74,
                            0.,
                        );
                    }
                    armor(
                        &rock,
                        black,
                        [f * 0.16, 0.89, 0.065],
                        [0.28, 0.53, 0.34],
                        -0.25,
                        0.,
                    );
                    armor(
                        &rock,
                        gun,
                        [f * 0.17, 0.55, 0.04],
                        [0.31, 0.57, 0.36],
                        0.53,
                        0.,
                    );
                    armor(
                        &cube,
                        black,
                        [f * 0.17, 0.24, -0.062],
                        [0.158, 0.39, 0.16],
                        -0.21,
                        0.,
                    );
                    armor(
                        &rock,
                        black,
                        [f * 0.17, 0.078, 0.083],
                        [0.26, 0.16, 0.57],
                        0.,
                        0.,
                    );
                }
            });
            continue;
        }
        let scale = if p.machine.is_some() {
            4.
        } else if p.body == 0 {
            1.
        } else {
            1.24
        };
        let coat = mat([
            0xec724c, 0x186679, 0xe4a63b, 0x913f53, 0x41785e, 0x475987, 0xd9d0bc,
        ][p.id % 7]);
        let dark = mat(SLATE);
        let skin = mat(if p.body == 0 {
            0xd49972
        } else {
            [0xcaa273, 0x987054, 0x564846][p.id % 3]
        });
        commands
            .spawn((
                Figure(p.id),
                Transform::from_scale(Vec3::splat(scale)),
                Visibility::default(),
            ))
            .with_children(|c| {
                c.spawn((
                    Mesh3d(if p.machine.is_some() {
                        cube.clone()
                    } else {
                        body.clone()
                    }),
                    MeshMaterial3d(coat.clone()),
                    Transform::from_xyz(0., 1.05, 0.).with_scale(if p.machine.is_some() {
                        Vec3::new(0.84, 0.84, 1.12)
                    } else {
                        Vec3::ONE
                    }),
                ));
                c.spawn((
                    Mesh3d(rock.clone()),
                    MeshMaterial3d(skin.clone()),
                    Transform::from_xyz(0., 1.71, 0.).with_scale(Vec3::splat(0.57)),
                ));
                c.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(dark.clone()),
                    Transform::from_xyz(0., 1.65, 0.27).with_scale(Vec3::new(0.22, 0.12, 0.21)),
                ));
                for f in [-1., 1.] {
                    if p.machine.is_some() {
                        c.spawn((
                            Mesh3d(cube.clone()),
                            MeshMaterial3d(dark.clone()),
                            Transform::from_xyz(f * 0.51, 1.19, -0.21)
                                .with_rotation(Quat::from_rotation_x(-0.41))
                                .with_scale(Vec3::new(0.19, 0.42, 1.4)),
                        ));
                    }
                    if p.body != 0 {
                        c.spawn((
                            Mesh3d(pine.clone()),
                            MeshMaterial3d(skin.clone()),
                            Transform::from_xyz(0.19 * f, 2., 0.).with_scale(Vec3::splat(0.25)),
                        ));
                    }
                    c.spawn((
                        Limb(p.id, f),
                        Mesh3d(cube.clone()),
                        MeshMaterial3d(dark.clone()),
                        Transform::from_xyz(f * 0.16, 0.36, 0.)
                            .with_scale(Vec3::new(0.21, 0.7, 0.24)),
                    ));
                    c.spawn((
                        Mesh3d(cube.clone()),
                        MeshMaterial3d(coat.clone()),
                        Transform::from_xyz(f * 0.35, 1.04, 0.)
                            .with_scale(Vec3::new(0.17, 0.59, 0.19)),
                    ));
                }
            });
    }
}
