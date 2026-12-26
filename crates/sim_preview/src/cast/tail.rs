//! A flexible brush, bob or rudder. The rest curve and skin share a
//! parameter so changing the silhouette also moves the bind skeleton.
use super::*;
use bevy::mesh::{
    Indices, PrimitiveTopology, VertexAttributeValues,
    skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
};
use std::f32::consts::TAU;

const BONES: usize = 5;
const RINGS: usize = 20;
const SIDES: usize = 16;

#[derive(Clone, Copy)]
struct Shape {
    // Cubic controls from the pelvis in (back, up) metres.
    curve: [[f32; 2]; 3],
    radius: [f32; 4],
    tip: usize,
}

fn shape(key: &str) -> Option<Shape> {
    Some(match key {
        "wolf" => Shape {
            curve: [[0.32, -0.05], [0.43, -0.86], [1.02, -0.68]],
            radius: [0.085, 0.19, 0.25, 0.],
            tip: 15,
        },
        "fox" => Shape {
            curve: [[0.32, -0.36], [0.91, -0.36], [1.12, 0.21]],
            radius: [0.064, 0.17, 0.39, 0.],
            tip: 14,
        },
        "lynx" => Shape {
            curve: [[0.11, 0.02], [0.30, -0.06], [0.32, -0.06]],
            radius: [0.062, 0.09, 0.15, 0.],
            tip: 13,
        },
        "wolf-b" => Shape {
            curve: [[0.2, 0.05], [0.42, 0.22], [0.5, 0.56]],
            radius: [0.07, 0.075, 0.05, 0.],
            tip: 16,
        },
        "wolf-c" => Shape {
            curve: [[0.3, 0.1], [0.62, 0.62], [0.22, 0.8]],
            radius: [0.08, 0.17, 0.2, 0.],
            tip: 15,
        },
        "fox-b" => Shape {
            curve: [[0.35, -0.2], [1.0, -0.5], [1.25, 0.0]],
            radius: [0.06, 0.16, 0.34, 0.],
            tip: 14,
        },
        "fox-c" => Shape {
            curve: [[0.34, -0.14], [0.98, 0.08], [0.82, 0.72]],
            radius: [0.077, 0.19, 0.32, 0.],
            tip: 12,
        },
        "lynx-b" => Shape {
            curve: [[0.3, -0.1], [0.6, -0.7], [0.95, -0.2]],
            radius: [0.045, 0.05, 0.045, 0.],
            tip: 17,
        },
        "lynx-c" => Shape {
            curve: [[0.3, 0.1], [0.8, 0.3], [0.9, 0.9]],
            radius: [0.08, 0.2, 0.26, 0.],
            tip: 14,
        },
        "otter" => Shape {
            curve: [[0.21, -0.12], [0.43, -0.64], [0.99, -0.56]],
            radius: [0.116, 0.11, 0.058, 0.],
            tip: RINGS,
        },
        _ => return None,
    })
}

impl Shape {
    fn section(self, t: f32) -> (Vec3, Vec3, f32) {
        let [a, b, c] = self.curve.map(|[back, up]| Vec3::new(0., up, -back));
        let [r, s, u, v] = self.radius;
        // A plume or a rudder leaves the body as thick as a limb: part of
        // the figure's outline, not something tied on behind. A whip, a bob
        // and a cat's thin tail stay as slight as they are.
        let r = if self.tip == RINGS { r.max(0.136) } else if s >= 0.15 { r.max(0.112) } else { r };
        let h = 1. - t;
        let center = 3. * h * h * t * a + 3. * h * t * t * b + t * t * t * c;
        let tangent = h * h * a + 2. * h * t * (b - a) + t * t * (c - b);
        let up = Vec3::X.cross(tangent).normalize();
        (center, up, h * h * h * r + 3. * h * h * t * s + 3. * h * t * t * u + t * t * t * v)
    }

    fn joints(self) -> [Vec3; BONES] {
        std::array::from_fn(|i| self.section(i as f32 / BONES as f32).0)
    }

    fn skin(self) -> Vec<Mesh> {
        let mut positions = Vec::new();
        let mut weights = Vec::new();
        let mut joints = Vec::new();
        let mut faces = vec![];
        let mut end = vec![];
        let mut tones = Vec::new();
        // A rudder is broader than it is deep; a brush is round.
        let (wide, deep) = if self.tip == RINGS { (1.22, 0.84) } else { (1., 1.) };
        for i in 0..=RINGS {
            let t = i as f32 / RINGS as f32;
            let (center, up, radius) = self.section(t);
            // Blend across each bend, holding the root firmly in the coat.
            let bone = (t * BONES as f32 - 0.5).clamp(0., (BONES - 1) as f32);
            let j = bone as u16;
            let w = bone.fract();
            for k in 0..SIDES {
                let (sin, cos) = (TAU * k as f32 / SIDES as f32).sin_cos();
                // A rudder is not a tube: a rounded ridge along the top, the
                // widest part low on the sides and a broad, nearly flat
                // underside.
                let (across, rise) = if self.tip == RINGS {
                    if sin > 0. { (cos * (1. - 0.3 * sin * sin), sin) } else { (cos, 0.42 * sin) }
                } else {
                    (cos, sin)
                };
                positions.push((center + radius * (wide * across * Vec3::X + deep * rise * up)).to_array());
                joints.push([j, (j + 1).min(BONES as u16 - 1), 0, 0]);
                weights.push([1. - w, w, 0., 0.]);
                // Painted like the body it grows from: darker along the
                // top where the weather falls, and in the coat's shadow at
                // the root.
                let root = 1. - 0.3 * (1. - (t / 0.12).min(1.));
                tones.push(root * (1. - 0.14 * sin.max(0.) - 0.05 * (1. - t)));
                if i < RINGS {
                    let a = (i * SIDES + k) as u16;
                    let b = (i * SIDES + (k + 1) % SIDES) as u16;
                    let n = SIDES as u16;
                    // The dyed tip begins in points, as fur does, and not
                    // at a ruled line round the brush.
                    // Half of each panel of the ring where the colour turns
                    // is one and half the other: a row of teeth.
                    let first = if i > self.tip { &mut end } else { &mut faces };
                    first.extend([a, a + n, b]);
                    if i + 1 < RINGS {
                        let second = if i >= self.tip { &mut end } else { &mut faces };
                        second.extend([b, a + n, b + n]);
                    }
                }
            }
        }
        // Calculate the normals before separating the differently dyed tip.
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(joints))
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weights)
            .with_inserted_attribute(
                Mesh::ATTRIBUTE_COLOR,
                tones.into_iter().map(|t| [t, t, t, 1.]).collect::<Vec<_>>(),
            )
            .with_inserted_indices(Indices::U16(faces.iter().chain(&end).copied().collect()));
        mesh.compute_area_weighted_normals();
        if self.tip == RINGS {
            return vec![mesh];
        }
        let tip = mesh.clone().with_inserted_indices(Indices::U16(end));
        mesh.insert_indices(Indices::U16(faces));
        vec![mesh, tip]
    }
}

#[derive(Resource, Default)]
struct Skins(std::collections::HashMap<&'static str, Skin>);

#[derive(Clone)]
struct Skin {
    meshes: Vec<Handle<Mesh>>,
    bind: Handle<SkinnedMeshInverseBindposes>,
}

impl Skin {
    fn build(world: &mut World, shape: Shape) -> Self {
        let mut assets = world.resource_mut::<Assets<Mesh>>();
        let meshes = shape.skin().into_iter().map(|mesh| assets.add(mesh)).collect();
        let inverse = shape.joints().map(|p| Mat4::from_translation(-p));
        let bind = world.resource_mut::<Assets<SkinnedMeshInverseBindposes>>()
            .add(SkinnedMeshInverseBindposes::from(inverse.to_vec()));
        Self { meshes, bind }
    }
}

#[derive(Component)]
pub(crate) struct Tail(pub [Entity; BONES]);

pub(super) fn spawn(
    commands: &mut Commands,
    root: Entity,
    id: usize,
    key: &'static str,
    pivot: Vec3,
    paints: Vec<Handle<StandardMaterial>>,
) {
    let shape = shape(key).unwrap();
    // Share geometry across residents. Only the joint transforms and
    // the material handles belong to an individual.
    commands.queue(move |world: &mut World| {
        world.init_resource::<Skins>();
        let skin = world.resource_scope(|world, mut skins: Mut<Skins>| {
            skins.0.entry(key).or_insert_with(|| Skin::build(world, shape)).clone()
        });
        // Start inside the coat so the attachment stays covered on turns.
        let pivot = pivot + Vec3::Z * 0.04;
        let hip = world.spawn((
            ChildOf(root),
            Sway { id, home: pivot, amp: [0.; 2] },
            Transform::from_translation(pivot),
            Visibility::Inherited,
        )).id();
        let mut parent = hip;
        let mut previous = Vec3::ZERO;
        let bones = shape.joints().map(|center| {
            parent = world.spawn((
                ChildOf(parent),
                Transform::from_translation(center - previous),
            )).id();
            previous = center;
            parent
        });
        world.entity_mut(hip).insert(Tail(bones));
        for (mesh, paint) in skin.meshes.into_iter().zip(paints) {
            world.spawn((
                ChildOf(hip),
                Mesh3d(mesh),
                MeshMaterial3d(paint),
                SkinnedMesh {
                    inverse_bindposes: skin.bind.clone(),
                    joints: bones.to_vec(),
                },
            ));
        }
    });
}

pub(super) fn flexible(key: &str) -> bool {
    shape(key).is_some()
}

/// The wave reaches the end of the brush after the hips have turned.
/// In a seat the weight comes off the floor. In bed it folds across the side.
pub(crate) fn bend(
    now: f32,
    phase: f32,
    stride: Option<crate::gait::Frame>,
    seat: f32,
    sleeping: bool,
) -> [Quat; BONES] {
    let side = if phase.cos() < 0. { -1. } else { 1. };
    let (cycle, swing, lift) = match stride {
        Some(step) if step.running => (TAU * step.phase, 0.125, 0.32),
        Some(step) => (TAU * step.phase, 0.09, 0.12),
        None => (now * 1.52 + phase, 0.052, 0.),
    };
    std::array::from_fn(|i| {
        let t = i as f32;
        if sleeping {
            return Quat::from_rotation_y(side * [1.49, 0.38, 0.35, 0.23, 0.10][i]);
        }
        let yaw = swing * (cycle - t * 0.58).sin()
            + side * seat * [0.56, 0.26, 0.18, 0.12, 0.06][i];
        let pitch = 0.019 * (cycle * 2. - t * 0.62).sin()
            + (lift + seat * 0.62) * [0.68, 0.29, 0.15, -0.06, -0.06][i];
        Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch)
    })
}

/// How a tail is carried for a feeling. It says what the face says, from
/// behind and from across a yard.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Carriage {
    /// Raised from the root, in radians over the whole tail; negative
    /// lets it sink and tucks a hanging one in.
    pub lift: f32,
    /// The swing from side to side: how far, and radians a second.
    pub wag: f32,
    pub rate: f32,
    /// 0 swings evenly; 1 lashes, held out one side and thrown to the other.
    pub lash: f32,
    /// The tip turned up.
    pub curl: f32,
    /// A quick shiver in the last third.
    pub twitch: f32,
}

/// What the tail knows of its owner apart from the line on screen.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Mood {
    pub pleased: bool,
    pub drowsy: bool,
    pub spirits: f32,
}

/// How freely resident `id` lets the tail give them away.
fn keen(id: usize) -> f32 {
    0.75 + 0.05 * (id.wrapping_mul(7919) % 11) as f32
}

/// The carriage for someone's place in a line, or for their own mood when
/// no line is up.
pub(crate) fn carriage(cue: Option<acting::Cue>, mood: Mood, id: usize) -> Carriage {
    use acting::{Part, Tone};
    let c = |lift, wag, rate, lash, curl, twitch| Carriage { lift, wag, rate, lash, curl, twitch };
    let own = if mood.drowsy {
        c(-0.18, 0., 1., 0., 0.05, 0.)
    } else if mood.pleased {
        c(0.14, 0.16, 4.6, 0., 0.1, 0.)
    } else {
        c(0.12 * mood.spirits.clamp(-1., 1.), 0., 1.5, 0., 0., 0.)
    };
    let Some(cue) = cue else { return own };
    let said = |tone| match tone {
        Tone::Plain => c(0.05, 0.07, 2.2, 0., 0., 0.),
        // A question mark.
        Tone::Ask => c(0.22, 0.05, 2., 0., 0.45, 0.),
        Tone::Warm => c(0.2, 0.26, 5.5, 0., 0.1, 0.),
        Tone::Merry => c(0.34, 0.42, 9.5, 0., 0.15, 0.),
        Tone::Weary => c(-0.22, 0., 1., 0., 0.08, 0.),
        Tone::Gripe => c(0.05, 0.3, 2.6, 0.8, 0., 0.),
        // Up, stiff and lashing.
        Tone::Cross => c(0.2, 0.46, 3.6, 1., 0., 0.1),
        // Down and in.
        Tone::Sorry => c(-0.3, 0., 1., 0., 0.12, 0.),
        Tone::Refuse => c(0.1, 0., 1., 0., 0., 0.25),
        Tone::Worry => c(-0.12, 0.05, 3., 0., 0., 0.35),
        Tone::Greet => c(0.3, 0.34, 8., 0., 0.1, 0.),
        Tone::Yes => c(0.12, 0.16, 5., 0., 0., 0.),
        Tone::No => c(0.05, 0.2, 3., 0.6, 0., 0.),
        Tone::Shrug => c(0., 0.1, 1.6, 0., 0.35, 0.),
        Tone::Think => c(0.05, 0.12, 1.2, 0., 0.3, 0.),
        Tone::Point => c(0.12, 0., 1., 0., 0., 0.),
        Tone::Count => c(0.08, 0., 1., 0., 0., 0.15),
        // Low and slow, with the tip going: enjoying it.
        Tone::Confide => c(0.02, 0.1, 1.8, 0., 0.3, 0.3),
        // Up and stiff, one slow sweep.
        Tone::Doubt => c(0.18, 0.12, 1.2, 0.4, 0., 0.),
    };
    let mut want = match cue.part {
        Part::Speaking => said(cue.tone),
        // The feeling stays in the tail after the words, quieter.
        Part::Spoke => {
            let held = said(cue.tone);
            Carriage { wag: held.wag * 0.5, twitch: held.twitch * 0.5, ..held }
        }
        Part::Hearing if cue.age < acting::TAKE_IN => own,
        Part::Hearing => match cue.tone {
            Tone::Warm => c(0.22, 0.3, 6., 0., 0.1, 0.),
            Tone::Merry => c(0.28, 0.34, 8.5, 0., 0.1, 0.),
            Tone::Greet => c(0.26, 0.3, 7.5, 0., 0.1, 0.),
            // Shouted at: down, in and very still.
            Tone::Cross => c(-0.28, 0., 1., 0., 0.12, 0.2),
            // One slow sweep while it is weighed.
            Tone::Sorry => c(0., 0.1, 1.4, 0., 0., 0.),
            Tone::Refuse => c(-0.18, 0., 1., 0., 0.05, 0.),
            Tone::Ask | Tone::Think => c(0.12, 0.04, 2., 0., 0.25, 0.),
            Tone::Gripe => c(0.06, 0.1, 2., 0.3, 0., 0.),
            // Still while it is said, then up when it lands.
            Tone::Confide if cue.age < 2.2 => c(0.1, 0., 1., 0., 0.2, 0.),
            Tone::Confide => c(0.3, 0.1, 3., 0., 0.4, 0.2),
            _ => c(0.05, 0.06, 2., 0., 0., 0.),
        },
    };
    want.wag *= keen(id);
    want
}

/// Each tail's carriage as it is now, on its way to the one wanted.
#[derive(Resource, Default)]
pub(crate) struct Tails(Vec<(Carriage, f32)>);

impl Tails {
    /// Move resident `id`'s tail toward `want` over `dt` seconds; the
    /// carriage to show and how far through its swing it is.
    /// `beat` is how far the island's own clock moved, which stops with it.
    pub(crate) fn step(&mut self, id: usize, want: Carriage, dt: f32, beat: f32) -> (Carriage, f32) {
        while self.0.len() <= id {
            // No two tails start their swing together.
            let born = self.0.len() as f32 * 1.7;
            self.0.push((default(), born));
        }
        let (now, swing) = &mut self.0[id];
        let ease = 1. - (-4.5 * dt.min(0.1)).exp();
        let go = |from: f32, to: f32| from + (to - from) * ease;
        // A still tail takes up the new beat at once; a swinging one
        // changes pace without jumping.
        let rate = if now.wag < 0.02 { want.rate } else { go(now.rate, want.rate) };
        *now = Carriage {
            lift: go(now.lift, want.lift),
            wag: go(now.wag, want.wag),
            rate,
            lash: go(now.lash, want.lash),
            curl: go(now.curl, want.curl),
            twitch: go(now.twitch, want.twitch),
        };
        *swing = (*swing + now.rate * beat.clamp(0., 0.1)).rem_euclid(TAU * 64.);
        (*now, *swing)
    }
}

impl Carriage {
    /// Where the swing is, from -1 to 1, `lag` radians behind the root.
    fn wave(&self, swing: f32, lag: f32) -> f32 {
        let even = (swing - lag).sin();
        let thrown = (3.5 * even).tanh() / 3.5_f32.tanh();
        even + (thrown - even) * self.lash
    }

    /// What the carriage adds to each bone of a flexible tail. `seat` is
    /// how far the owner is sat down, where a tail has less room.
    pub(crate) fn bones(&self, swing: f32, now: f32, seat: f32) -> [Quat; BONES] {
        let room = 1. - 0.75 * seat;
        std::array::from_fn(|i| {
            let yaw = self.wag * room * self.wave(swing, i as f32 * 0.5) * [0.3, 0.3, 0.3, 0.28, 0.25][i];
            // A sinking tail goes down at the root and keeps its tip off
            // the floor.
            let share = if self.lift < 0. {
                [0.45, 0.25, 0., -0.15, -0.25][i]
            } else {
                [0.45, 0.25, 0.15, 0.1, 0.05][i]
            };
            let pitch = self.lift * (1. - seat) * share
                + self.curl * room * [0., 0.05, 0.2, 0.35, 0.4][i]
                + self.twitch * (now * 17.).sin() * [0., 0., 0.08, 0.25, 0.45][i];
            Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch)
        })
    }

    /// The same for a tail that is one stiff piece: its swing and its lift.
    pub(crate) fn stiff(&self, swing: f32, seat: f32) -> (f32, f32) {
        (1.1 * self.wag * (1. - 0.75 * seat) * self.wave(swing, 0.), 0.6 * self.lift * (1. - seat))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tail_says_what_the_line_means() {
        use acting::{Cue, Part, Tone};
        let on = |part, tone| carriage(Some(Cue { part, tone, age: 1., with: None }), Mood::default(), 3);
        let (merry, cross, sorry) = (
            on(Part::Speaking, Tone::Merry),
            on(Part::Speaking, Tone::Cross),
            on(Part::Speaking, Tone::Sorry),
        );
        // Delight is up and fast; anger is up and thrown; an apology is down and still.
        assert!(merry.lift > 0.25 && merry.wag > 0.25 && merry.rate > 8. && merry.lash == 0.);
        assert!(cross.lift > 0.1 && cross.wag > 0.3 && cross.lash == 1. && cross.rate < 5.);
        assert!(sorry.lift < -0.2 && sorry.wag == 0.);
        // A lash spends its time out at the ends; an even swing does not.
        let ends = |c: Carriage| (0..200).filter(|k| c.wave(*k as f32 * TAU / 200., 0.).abs() > 0.9).count();
        assert!(ends(cross) > 2 * ends(merry), "{} {}", ends(cross), ends(merry));
        // Kindness heard wags; anger heard goes down, after it has sunk in.
        assert!(on(Part::Hearing, Tone::Warm).wag > 0.2 && on(Part::Hearing, Tone::Cross).lift < -0.2);
        let early = carriage(
            Some(Cue { part: Part::Hearing, tone: Tone::Cross, age: 0.1, with: None }),
            Mood::default(),
            3,
        );
        assert_eq!(early, Carriage { rate: 1.5, ..default() });
        // After the words the swing is quieter but the height is kept.
        let after = on(Part::Spoke, Tone::Merry);
        assert!(after.wag < merry.wag && after.lift == merry.lift);
        // With no line the tail has its owner's mood, and people differ.
        let glad = carriage(None, Mood { pleased: true, ..default() }, 3);
        let tired = carriage(None, Mood { drowsy: true, ..default() }, 3);
        assert!(glad.wag > 0.1 && glad.lift > 0. && tired.lift < 0. && tired.wag == 0.);
        assert!((0..40).map(keen).fold(0., f32::max) > (0..40).map(keen).fold(9., f32::min) + 0.3);
        // It gets there by degrees and keeps swinging without a jump.
        let mut tails = Tails::default();
        let (first, mut last) = tails.step(5, merry, 0.016, 0.016);
        assert!(first.lift > 0. && first.lift < 0.1 * merry.lift + 0.02);
        for _ in 0..240 {
            let (now, swing) = tails.step(5, merry, 0.016, 0.016);
            assert!((swing - last).abs() < 0.2);
            last = swing;
            assert!(now.lift <= merry.lift + 1e-4);
        }
        // Paused, it holds its place in the swing.
        let (now, swing) = tails.step(5, merry, 0.016, 0.);
        assert!((now.lift - merry.lift).abs() < 0.01 && swing == last);
    }

    #[test]
    fn tails_stay_above_the_floor_through_a_stride_and_a_sit() {
        for design in DESIGNS.iter().filter(|d| flexible(d.key)) {
            let shape = shape(design.key).unwrap();
            let piece = design.parts.iter().find(|p| p.role == Role::Tail).unwrap();
            let skins = shape.skin();
            assert_eq!(skins.len(), piece.paint.len());
            // Both colours use the same vertex buffer with different indices.
            let mesh = &skins[0];
            let Some(VertexAttributeValues::Float32x3(points)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
            let Some(VertexAttributeValues::Uint16x4(bones)) =
                mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX) else { panic!() };
            let Some(VertexAttributeValues::Float32x4(weights)) =
                mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT) else { panic!() };
            for frame in 0..32 {
                let phase = frame as f32 / 32.;
                let walk = crate::gait::Frame { phase, hip: piece.pivot[1], running: false, lean: 0., gain: 1., deep: 0. };
                for (stride, seat) in [
                    (None, 0.),
                    (Some(walk), 0.),
                    (Some(crate::gait::Frame { running: true, ..walk }), 0.),
                    (None, phase),
                    (None, 1.),
                ] {
                  // Every feeling a tail can be carried with, at this
                  // moment of its swing.
                  let feelings = acting::Tone::ALL.into_iter().flat_map(|tone| {
                      [acting::Part::Speaking, acting::Part::Hearing].map(|part| {
                          let cue = acting::Cue { part, tone, age: 1., with: None };
                          carriage(Some(cue), Mood::default(), 10)
                      })
                  });
                  for felt in feelings.chain([Carriage::default()]) {
                    let plain = bend(phase * TAU / 1.52, 0., stride, seat, false);
                    let acted = felt.bones(phase * TAU, phase * 3., seat);
                    let rotations: [Quat; BONES] = std::array::from_fn(|i| acted[i] * plain[i]);
                    let hip = piece.pivot[1] * (1. - seat) + crate::furniture::CHAIR_CUSHION * seat;
                    let mut transform = Mat4::from_translation(Vec3::Y * hip);
                    let centers = shape.joints();
                    let matrices: [Mat4; BONES] = std::array::from_fn(|i| {
                        transform *= Mat4::from_translation(centers[i])
                            * Mat4::from_quat(rotations[i])
                            * Mat4::from_translation(-centers[i]);
                        transform
                    });
                    for (i, point) in points.iter().enumerate() {
                        let mut p = Vec3::ZERO;
                        for j in 0..2 {
                            p += matrices[bones[i][j] as usize].transform_point3((*point).into())
                                * weights[i][j];
                        }
                        assert!(p.y > 0., "{} {phase} {seat} {p:?} {felt:?}", design.key);
                    }
                  }
                }
            }
        }
    }
}
