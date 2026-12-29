// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sorrel's sheep as you see them: a deep fleece in locks, grubby underneath,
//! on four thin legs; a long face that goes down to the grass and comes up
//! to look at whatever is coming; and a smudge of her red on every rump.
//! Posed each frame from what the game says each one is doing.

use crate::faces::sculpt::{Leaf, Rgb, Skin, ball, carve, ease, hex, join, leaf, lock, scoop, taper, tuft};
use crate::rest::{Settle, in_detail, unseen};
use bevy::prelude::*;
use tango_core::flock::Doing;

#[derive(Component)]
pub struct Woolly {
    which: usize,
    /// Head: how far down (0 up .. 1 in the grass), and turned to one side.
    head: Vec2,
    /// 0 standing .. 1 folded up on the ground.
    down: f32,
    clock: f32,
}

#[derive(Component, Clone, Copy, PartialEq)]
pub enum Part {
    Body,
    Neck,
    Head,
    /// It hangs straight down whatever her neck is doing.
    Bell,
    /// From the shoulder or hip to the knee, and from there to the ground.
    Leg(usize),
    Shin(usize),
    Tail,
}

const HIP: [Vec3; 4] = [Vec3::new(-0.115, 0.41, -0.28), Vec3::new(0.115, 0.41, -0.28), Vec3::new(-0.125, 0.41, 0.29), Vec3::new(0.125, 0.41, 0.29)];
/// Where the leg bends below that, the front ones and the back.
const KNEE: [Vec3; 2] = [Vec3::new(0.0, -0.18, 0.0), Vec3::new(0.0, -0.17, 0.05)];
const NECK: Vec3 = Vec3::new(0.0, 0.62, -0.38);
const NAPE: Vec3 = Vec3::new(0.0, 0.0, -0.29);
const DOCK: Vec3 = Vec3::new(0.0, 0.67, 0.49);

/// One kind of sheep: her fleece, the grease and dirt down in it, her face
/// and legs, and how freckled those are.
struct Coat {
    wool: Rgb,
    deep: Rgb,
    face: Rgb,
    freckle: Rgb,
    speckled: f32,
}

fn coats() -> [Coat; 5] {
    let coat = |wool, deep, face, freckle, speckled| Coat { wool: hex(wool), deep: hex(deep), face: hex(face), freckle: hex(freckle), speckled };
    [
        coat(0xd6cab0, 0x7d6b54, 0x2b2522, 0x3a322d, 0.3),
        coat(0xcfc3aa, 0x766650, 0xc2b196, 0x4a3d34, 0.34),
        coat(0xa79e92, 0x574f48, 0x332d2b, 0x5a514b, 0.4),
        // Milk still.
        coat(0xe6decc, 0xa8987f, 0x3d3430, 0xe0d6c4, 0.25),
        // And the dark ewe, gone rusty along the back with the sun.
        coat(0x57433a, 0x241b18, 0x1d1918, 0x2a2422, 0.2),
    ]
}
const LAMB: usize = 3;
const BOLD: usize = 4;

/// How far out the wool is at a point, 0 in a parting to 1 at the tip of a
/// lock: big soft clumps `size` across, and crimped locks all over those.
fn wool(p: Vec3, size: f32) -> f32 {
    let bent = p + Vec3::new((p.y * 31.0 + p.z * 17.0).sin(), (p.z * 29.0 + p.x * 23.0).sin(), (p.x * 37.0 + p.y * 19.0).sin()) * size * 0.22;
    0.5 * (1.0 - tuft(bent, Vec3::splat(size)).0.powi(2)) + 0.5 * (1.0 - tuft(bent, Vec3::splat(size * 0.42)).0)
}

/// The fleece grown out from a bare shape in clumps `size` across.
fn fleece(bare: impl Fn(Vec3) -> f32, size: f32, long: f32) -> impl Fn(Vec3) -> f32 {
    move |p| {
        let d = bare(p);
        if d.abs() > 0.09 { d } else { d - long * wool(p, size) }
    }
}

/// Barrel, shoulders and rump, and the tops of the legs under the wool.
fn trunk(p: Vec3, lean: f32) -> f32 {
    let q = Vec3::new(p.x.abs(), p.y, p.z);
    let v = Vec3::new;
    let barrel = ball(q, v(0.0, 0.575 + 0.02 * lean, 0.02), v(0.225, 0.225, 0.42) - Vec3::new(0.05, 0.06, 0.0) * lean);
    let withers = ball(q, v(0.0, 0.61, -0.25), v(0.18, 0.20, 0.21) - Vec3::splat(0.025 * lean));
    let rump = ball(q, v(0.0, 0.605, 0.27), v(0.205, 0.215, 0.21) - Vec3::splat(0.025 * lean));
    let fore = taper(q, v(0.105, 0.53, -0.28), v(0.115, 0.37, -0.285), 0.085, 0.052, 1.0);
    let ham = taper(q, v(0.12, 0.56, 0.29), v(0.125, 0.36, 0.30), 0.11, 0.058, 1.0);
    let scruff = taper(q, v(0.0, 0.62, -0.30), v(0.0, 0.66, -0.44), 0.15, 0.115, 1.0);
    let back = join(join(barrel, withers, 0.16), rump, 0.16);
    join(join(join(back, fore, 0.07), ham, 0.08), scruff, 0.10)
}

/// Skull and muzzle, looking along -z from where it joins the neck.
fn skull(p: Vec3) -> f32 {
    let q = Vec3::new(p.x.abs(), p.y, p.z);
    let v = Vec3::new;
    let crown = ball(q, v(0.0, 0.012, -0.045), v(0.070, 0.074, 0.088));
    let snout = taper(q, v(0.0, -0.004, -0.08), v(0.0, -0.030, -0.205), 0.055, 0.037, 1.18);
    // The bridge of her nose stands up in an arch.
    let bridge = taper(q, v(0.0, 0.036, -0.09), v(0.0, 0.004, -0.205), 0.028, 0.020, 1.0);
    let cheek = ball(q, v(0.032, -0.026, -0.068), v(0.036, 0.046, 0.058));
    let lip = ball(q, v(0.014, -0.036, -0.222), v(0.029, 0.029, 0.026));
    let head = join(join(join(join(crown, snout, 0.05), bridge, 0.03), cheek, 0.035), lip, 0.025);
    let socket = ball(q, v(0.074, 0.030, -0.092), v(0.020, 0.018, 0.024));
    let nostril = ball(q, v(0.017, -0.020, -0.247), v(0.006, 0.010, 0.008));
    scoop(scoop(head, socket, 0.018), nostril, 0.008)
}

/// The middle of her right eye.
const EYE: Vec3 = Vec3::new(0.0535, 0.029, -0.093);

fn face(p: Vec3, c: &Coat) -> Rgb {
    let q = Vec3::new(p.x.abs(), p.y, p.z);
    let spot = ease(1.0 - c.speckled, 1.12 - c.speckled, tuft(p, Vec3::splat(0.026)).1) * ease(0.95, 0.6, tuft(p, Vec3::splat(0.026)).0);
    let mut fur = c.face.lerp(c.freckle, spot);
    // Paler on the lips and round the eye, black in the nostrils, the mouth and the lashes.
    fur = fur.lerp(fur * 0.6 + Vec3::splat(0.035), ease(-0.195, -0.235, p.z));
    fur = fur.lerp(hex(0x0f0c0b), ease(0.030, 0.021, q.distance(EYE)));
    fur = fur.lerp(hex(0x0f0c0b), ease(0.015, 0.008, q.distance(Vec3::new(0.017, -0.020, -0.244))));
    let mouth = -0.043 + 0.10 * q.x * q.x / 0.03;
    fur.lerp(fur * 0.25, ease(0.006, 0.002, (p.y - mouth).abs()) * ease(-0.165, -0.185, p.z))
}

/// The bare shapes, which every coat is dyed on.
struct Shapes {
    trunk: Skin,
    neck: Skin,
    tail: Skin,
    cap: Skin,
    skull: Skin,
    /// Upper and lower, front and back.
    legs: [[Skin; 2]; 2],
    size: f32,
}

fn shapes(lamb: bool) -> Shapes {
    let v = Vec3::new;
    let none = |_: Vec3, _: Vec3| Vec3::ONE;
    let (size, long, lean) = if lamb { (0.055, 0.012, 1.0) } else { (0.088, 0.034, 0.0) };
    let cell = if lamb { 0.010 } else { 0.0115 };
    let neck = |p: Vec3| taper(p, v(0.0, 0.0, 0.02), v(0.0, 0.0, -0.27), 0.115 - 0.02 * lean, 0.066 - 0.008 * lean, 1.15);
    let tail = |p: Vec3| taper(p, Vec3::ZERO, v(0.0, if lamb { -0.21 } else { -0.13 }, 0.025), 0.028, 0.022, 1.0);
    // A mop between the ears.
    let cap = |p: Vec3| join(ball(p, v(0.0, 0.058, -0.030), v(0.052, 0.034, 0.055)), ball(p, v(0.0, 0.020, 0.015), v(0.066, 0.066, 0.045)), 0.04);
    let leg = |end: usize, low: bool| {
        let knee = KNEE[end];
        if !low {
            let (top, mid) = (if end == 0 { 0.050 } else { 0.060 }, if end == 0 { 0.027 } else { 0.024 });
            return carve(move |p| join(taper(p, Vec3::ZERO, knee, top, mid, 1.0), ball(p, knee, Vec3::splat(0.029)), 0.02), none, v(-0.08, -0.24, -0.08), v(0.08, 0.08, 0.12), 0.011);
        }
        let foot = v(0.0, -HIP[0].y - knee.y, -knee.z);
        let shape = move |p: Vec3| {
            let q = v(p.x.abs(), p.y, p.z);
            let ankle = foot + v(0.0, 0.062, 0.004);
            let bone = join(taper(q, Vec3::ZERO, ankle, 0.024, 0.0175, 1.0), ball(q, ankle, v(0.024, 0.024, 0.027)), 0.02);
            // Two toes, flat to the ground.
            let toe = taper(q, foot + v(0.012, 0.045, -0.006), foot + v(0.013, 0.010, -0.018), 0.015, 0.021, 1.0);
            join(bone, toe, 0.012).max(foot.y - p.y)
        };
        carve(shape, none, v(-0.05, -0.27, -0.10), v(0.05, 0.05, 0.05), 0.008)
    };
    Shapes {
        trunk: carve(fleece(|p| trunk(p, lean), size, long), none, v(-0.36, 0.22, -0.64), v(0.36, 0.94, 0.62), cell),
        neck: carve(fleece(neck, size * 0.8, long * 0.8), none, v(-0.19, -0.2, -0.40), v(0.19, 0.2, 0.18), cell),
        tail: carve(fleece(tail, size * 0.7, long * 0.6), none, v(-0.09, -0.3, -0.09), v(0.09, 0.09, 0.12), 0.012),
        cap: carve(fleece(cap, 0.045, 0.014), none, v(-0.11, -0.09, -0.12), v(0.11, 0.13, 0.10), 0.009),
        skull: carve(skull, none, v(-0.10, -0.11, -0.27), v(0.10, 0.11, 0.07), 0.0065),
        legs: [0, 1].map(|end| [leg(end, false), leg(end, true)]),
        size,
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, sync.in_set(crate::Stage::Show));
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let Some(flock) = &play.game.flock else {
        return;
    };
    let mut paint = |rough: f32, shine: f32, metal: f32| materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: rough, reflectance: shine, metallic: metal, ..default() });
    let (hide, wet, brass) = (paint(0.95, 0.15, 0.0), paint(0.12, 0.5, 0.0), paint(0.38, 0.5, 0.85));
    let raddle = hex(0xa2392b);
    let v = Vec3::new;

    // Amber, with the pupil a slot lying level.
    let mut eyes = carve(
        |p| ball(p, EYE, Vec3::splat(0.0165)),
        |p, _| hex(0x86602a).lerp(hex(0x0c0908), ease(1.15, 0.85, ((p.y - EYE.y) / 0.0058).powi(2) + ((p.z - EYE.z + 0.003) / 0.0120).powi(2))),
        EYE - 0.024,
        EYE + 0.024,
        0.0032,
    );
    eyes.add(eyes.copy().mirrored());
    let eyes = meshes.add(eyes.mesh(1.0));
    let mut bell = carve(
        |p| scoop(taper(p, v(0.0, -0.012, 0.0), v(0.0, -0.062, 0.0), 0.021, 0.033, 1.0).max(-0.075 - p.y), taper(p, v(0.0, -0.03, 0.0), v(0.0, -0.10, 0.0), 0.014, 0.031, 1.0), 0.004),
        |p, _| hex(0xc49a3c) * (0.75 + 0.5 * tuft(p, Vec3::splat(0.02)).1),
        v(-0.05, -0.11, -0.05),
        v(0.05, 0.02, 0.05),
        0.006,
    );
    bell.add(carve(|p| ball(p, v(0.0, -0.074, 0.0), Vec3::splat(0.011)), |_, _| hex(0x6d5a35), v(-0.02, -0.1, -0.02), v(0.02, -0.05, 0.02), 0.005));
    let bell = meshes.add(bell.mesh(1.0));

    /// A coat, cut and dyed and ready to put on.
    struct Dressed {
        trunk: Handle<Mesh>,
        neck: Handle<Mesh>,
        tail: Handle<Mesh>,
        head: Handle<Mesh>,
        legs: [[Handle<Mesh>; 2]; 2],
    }
    let (ewe, lamb) = (shapes(false), shapes(true));
    let dressed: Vec<Dressed> = coats()
        .iter()
        .enumerate()
        .map(|(kind, c)| {
            let s = if kind == LAMB { &lamb } else { &ewe };
            // Pale at the tips of the locks and dark in the partings, and
            // dirtier the nearer the ground it is.
            let dyed = |p: Vec3, n: Vec3, size: f32, low: f32| {
                let (out, own) = (wool(p, size), tuft(p, Vec3::splat(size * 1.7)).1);
                let dirt = 0.42 * ease(0.0, -0.9, n.y) + 0.25 * low;
                c.wool.lerp(c.deep, (0.9 * ease(0.62, 0.12, out) + dirt).min(1.0)) * (0.88 + 0.2 * own)
            };
            let trunk = s.trunk.dyed(|p, n| {
                let fur = dyed(p, n, s.size, ease(0.50, 0.32, p.y));
                let mark = ease(0.17, 0.09, p.distance(v(0.06, 0.82, 0.30)) + 0.05 * tuft(p, Vec3::splat(0.05)).1);
                fur.lerp(raddle * (0.55 + 0.5 * wool(p, s.size)), 0.85 * mark)
            });
            let neck = s.neck.dyed(|p, n| {
                let fur = dyed(p, n, s.size * 0.8, 0.0);
                if kind == BOLD { fur.lerp(raddle * 0.8, ease(0.022, 0.016, (p.z + 0.15).abs())) } else { fur }
            });
            let mut head = s.skull.dyed(|p, _| face(p, c));
            head.add(s.cap.dyed(|p, n| dyed(p, n, 0.045, 0.0)));
            let ear = leaf(&Leaf { long: 0.122, wide: 0.043, cup: 0.55, round: false, back: 0.03 }, c.face, c.face.lerp(hex(0xb98a7c), 0.4), c.face * 0.8);
            let ear = ear.moved(v(0.056, 0.040, -0.018), Quat::from_rotation_y(0.30) * Quat::from_rotation_z(-1.72) * Quat::from_rotation_y(0.5));
            head.add(ear.copy().mirrored());
            head.add(ear);
            if kind == BOLD {
                let horn = lock(v(0.034, 0.070, -0.020), v(0.085, 0.150, 0.045), v(0.125, 0.055, 0.080), 0.021, 0.85, Vec3::Z, hex(0x8a7a60), hex(0x40362c));
                head.add(horn.copy().mirrored());
                head.add(horn);
            }
            let legs = [0, 1].map(|end| {
                [0, 1].map(|low| {
                    let foot = -HIP[0].y - KNEE[end].y;
                    let leg = s.legs[end][low].dyed(|p, n| {
                        let fur = face(p + v(0.0, 0.4, 0.4), c);
                        let up = if low == 0 { dyed(p, n, 0.05, 0.4).lerp(fur, ease(-0.05, -0.10, p.y)) } else { fur };
                        // Hooves, and mud over them.
                        if low == 1 { up.lerp(hex(0x5b4a38), 0.35 * ease(foot + 0.12, foot + 0.05, p.y)).lerp(hex(0x16110e), ease(foot + 0.042, foot + 0.034, p.y)) } else { up }
                    });
                    meshes.add(leg.mesh(1.0))
                })
            });
            // A lamb is all head.
            let big = if kind == LAMB { 1.28 } else { 1.12 };
            Dressed { trunk: meshes.add(trunk.mesh(1.0)), neck: meshes.add(neck.mesh(1.0)), tail: meshes.add(s.tail.dyed(|p, n| dyed(p, n, s.size * 0.7, 0.3)).mesh(1.0)), head: meshes.add(head.mesh(big)), legs }
        })
        .collect();

    for (which, s) in flock.sheep.iter().enumerate() {
        let kind = if s.bold {
            BOLD
        } else if s.size < 0.7 {
            LAMB
        } else {
            [0, 0, 1, 0, 2][which % 5]
        };
        let coat = &dressed[kind];
        let root = commands
            .spawn((Woolly { which, head: Vec2::ZERO, down: 0.0, clock: which as f32 * 2.3 }, Transform::from_translation(s.pos).with_scale(Vec3::splat(s.size)), Visibility::Visible))
            .id();
        let mut bone = |on: Entity, part: Part, at: Vec3, mesh: &Handle<Mesh>, material: &Handle<StandardMaterial>| {
            commands.spawn((part, Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), Transform::from_translation(at), ChildOf(on))).id()
        };
        let body = bone(root, Part::Body, Vec3::ZERO, &coat.trunk, &hide);
        bone(body, Part::Tail, DOCK, &coat.tail, &hide);
        let neck = bone(body, Part::Neck, NECK, &coat.neck, &hide);
        let head = bone(neck, Part::Head, NAPE, &coat.head, &hide);
        if s.bold {
            bone(neck, Part::Bell, v(0.0, -0.115, -0.15), &bell, &brass);
        }
        for (i, hip) in HIP.iter().enumerate() {
            let leg = bone(body, Part::Leg(i), *hip, &coat.legs[i / 2][0], &hide);
            bone(leg, Part::Shin(i), KNEE[i / 2], &coat.legs[i / 2][1], &hide);
        }
        let big = if kind == LAMB { 1.28 } else { 1.12 };
        commands.spawn((Mesh3d(eyes.clone()), MeshMaterial3d(wet.clone()), Transform::from_scale(Vec3::splat(big)), ChildOf(head)));
    }
}

pub fn sync(
    play: Res<crate::Play>,
    time: Res<Time>,
    mut roots: Query<(&mut Woolly, &mut Transform, &Children)>,
    mut parts: Query<(&Part, &mut Transform, Option<&Children>), Without<Woolly>>,
    cam: Single<(&Transform, &Projection), (With<crate::MainCam>, Without<Woolly>, Without<Part>)>,
) {
    let everybody = play.cam == crate::CamMode::Cinema || play.shot.is_some();
    let Some(flock) = &play.game.flock else {
        return;
    };
    let frozen = play.paused || play.waiting;
    let dt = if frozen { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1) };
    for (mut w, mut root, children) in &mut roots {
        let Some(s) = flock.sheep.get(w.which) else {
            continue;
        };
        w.clock += dt;
        let t = w.clock;
        // Stand square to the slope, mostly.
        let n = play.game.world.normal(s.pos.x, s.pos.z);
        let lean = Quat::from_rotation_arc(Vec3::Y, Vec3::Y.lerp(n, 0.75).normalize());
        let scale = root.scale;
        let near = everybody || in_detail(cam.0, cam.1, s.pos, s.size);
        let to = Transform { translation: s.pos, rotation: lean * Quat::from_rotation_y(-s.heading), scale };
        root.settle_within(to, if near { 0.0 } else { unseen(cam.0, cam.1, s.pos) });
        // A flock on the far hill is seen to move, not to chew.
        if !near {
            continue;
        }
        let lying = s.doing == Doing::Lying;
        let ease = |rate: f32| if frozen { 1.0 } else { 1.0 - (-rate * dt).exp() };
        w.down += ((lying as u8 as f32) - w.down) * ease(2.5);
        // Head: down to graze with a nibble in it, level to walk, up to look.
        let (pitch, yaw) = match s.doing {
            Doing::Grazing => (0.92 + 0.03 * (t * 5.0).sin(), 0.3 * (t * 0.4 + w.which as f32).sin()),
            Doing::Lying => (0.0, 0.0),
            Doing::Standing | Doing::Following => (-0.12, 0.0),
            Doing::Walking => (0.18, 0.0),
            Doing::Running => (-0.02, 0.0),
        };
        let yaw = match s.gaze.filter(|_| !matches!(s.doing, Doing::Grazing | Doing::Running)) {
            Some(at) => {
                let d = Quat::from_rotation_y(s.heading) * (at - s.pos);
                d.x.atan2(-d.z).clamp(-1.3, 1.3)
            }
            None => yaw,
        };
        let k = ease(if s.doing == Doing::Grazing { 3.0 } else { 7.0 });
        w.head = w.head.lerp(Vec2::new(pitch, yaw), k);
        // Legs go with the ground covered; a run has a bound in it.
        let pace = (s.speed / 0.3).min(1.0);
        let running = ((s.speed - 1.6) / 1.5).clamp(0.0, 1.0);
        let phase = s.stride / s.size * 6.5;
        let bound = running * 0.05 * (phase * 2.0).sin().abs();
        let (head, down) = (w.head, w.down);
        // How far up from level the neck stands, and the face.
        let rise = 0.75 - 2.1 * head.x - 0.2 * down;
        let look = -0.35 - 1.0 * head.x + 0.03 * pace * (phase * 2.0).sin();
        // Chewing it over goes from side to side.
        let chew = if matches!(s.doing, Doing::Standing | Doing::Lying) { 0.035 * (t * 6.5).sin() * (t * 0.31 + w.which as f32).sin().max(0.0) } else { 0.0 };
        let step = |i: usize| {
            // Diagonal pairs at a walk, front and back pairs at a run.
            let turn = match (running > 0.5, i) {
                (true, 0 | 1) => 0.0,
                (true, _) => 2.2,
                (false, 0 | 3) => 0.0,
                (false, _) => std::f32::consts::PI,
            };
            let a = phase + turn;
            // The swing, and how far off the ground it is while it comes forward.
            ((0.5 + 0.2 * running) * pace * a.sin(), pace * a.cos().max(0.0))
        };
        let pose = |part: &Part, tf: &mut Transform| match *part {
            Part::Body => {
                let breath = 1.0 + 0.008 * (t * 2.1).sin();
                tf.translation = Vec3::new(0.0, bound - 0.29 * down, 0.0);
                tf.rotation = Quat::from_rotation_x(running * 0.06 * (phase * 2.0).sin());
                tf.scale = Vec3::new(breath, 1.0, 1.0);
            }
            Part::Neck => tf.rotation = Quat::from_rotation_y(-head.y * 0.6) * Quat::from_rotation_x(rise),
            Part::Head => tf.rotation = Quat::from_rotation_x(-rise) * Quat::from_rotation_y(-head.y * 0.4) * Quat::from_rotation_x(look) * Quat::from_rotation_z(chew),
            Part::Bell => tf.rotation = Quat::from_rotation_x(-rise + 0.35 * pace * (phase * 2.0).sin()),
            Part::Leg(i) => {
                let (swing, lift) = step(i);
                let bent = if i < 2 { swing + 0.25 * lift } else { swing - 0.3 * lift };
                tf.rotation = Quat::from_rotation_x(bent * (1.0 - down) + 1.25 * down);
            }
            Part::Shin(i) => {
                let lift = step(i).1;
                let bent = if i < 2 { -1.0 * lift } else { 0.55 * lift };
                tf.rotation = Quat::from_rotation_x(bent * (1.0 - down) - 2.8 * down);
            }
            Part::Tail => {
                let wag = if s.size < 0.7 && s.speed > 0.3 || s.doing == Doing::Following { 0.6 * (t * 16.0).sin() } else { 0.08 * (t * 1.3).sin() };
                tf.rotation = Quat::from_rotation_z(wag);
            }
        };
        // The body, and what hangs off it.
        let mut below: Vec<Entity> = children.iter().collect();
        while let Some(id) = below.pop() {
            let Ok((part, mut at, kids)) = parts.get_mut(id) else { continue };
            let mut tf = *at;
            pose(part, &mut tf);
            at.settle(tf);
            below.extend(kids.into_iter().flat_map(|k| k.iter()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn her_feet_reach_the_ground_and_her_mouth_the_grass() {
        for end in [0, 1] {
            let shin = &shapes(false).legs[end][1];
            let low = shin.points.iter().map(|p| p.y).fold(f32::MAX, f32::min) + HIP[end * 2].y + KNEE[end].y;
            assert!(low.abs() < 0.01, "her hooves are at {low}");
        }
        // As `sync` has her with her head right down.
        let (rise, look) = (0.75 - 2.1 * 0.92f32, -0.35 - 0.92f32);
        let mouth = NECK + Quat::from_rotation_x(rise) * NAPE + Quat::from_rotation_x(look) * Vec3::new(0.0, -0.03, -0.24) * 1.12;
        assert!((0.0..0.14).contains(&mouth.y), "her mouth is at {}", mouth.y);
    }
}
