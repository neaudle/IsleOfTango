//! Articulated limbs and spine for the modelled residents.
//! The torso and head blend from pelvis to chest to skull across both meshes.
//! The shoulders hang from the chest, while the hips stay on the figure.
//!
//! A design's arm or leg is one rigid part in its GLB. Once that part has
//! loaded it is rebuilt here as a skinned mesh in the figure's own space:
//! its top follows the body, the upper half the swinging `Limb` or `Arm`,
//! and the lower half a knee or elbow joint that `bend` folds. Canines
//! and cats also have a hock and a pad joint below the knee. The cloth
//! stretches across the hip and shoulder instead of turning as a block, and
//! a seated or striding leg folds where a leg does. The Icons and the relay
//! crawler are machines and keep their rigid parts.
//!
//! A `whole` design (humans, canines and cats) goes further: its body is one
//! seamless skin from collar to claws or boots in the GLB, and every vertex
//! already knows which of the fifteen joints it follows (`Frame`). Nothing
//! is cut or weighed here for those.
pub(crate) mod spine;
mod paw;
mod ears;
use paw::Paw;
use crate::activity::{Arm, Walking};
use crate::scene::Limb;
use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::NoAutoAabb;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::mesh::{PrimitiveTopology, VertexAttributeValues};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Chain {
    Leg,
    Arm,
    Spine,
}

/// Longest edge left inside a band where two joints share the cloth.
const MAX_EDGE: f32 = 0.045;
/// Where along a limb the knee or elbow sits.
pub(crate) const MID: f32 = 0.5;

/// The joints one limb hangs on, in the figure's space at rest.
#[derive(Clone, Copy)]
pub(crate) struct Rig {
    pub chain: Chain,
    /// Mesh origin (hip, shoulder, body origin or neck).
    pub root: Vec3,
    /// Where the upper joint's entity rests (a `Limb` rests below its hip).
    pub upper: Vec3,
    /// Knee, elbow or neck.
    pub mid: Vec3,
    /// Vertical drop from the root to the sole or the grip.
    pub length: f32,
    /// Body, upper joint, lower joint.
    pub joints: [Entity; 3],
    pub paw: Option<Paw>,
}

/// A limb part still drawn rigid, waiting for its GLB to load.
#[derive(Component)]
pub(crate) struct Pending {
    key: (&'static str, usize, usize),
    rig: Rig,
}

impl Rig {
    pub(crate) fn leg(
        limb: &mut ChildSpawnerCommands,
        figure: Entity,
        key: &str,
        root: Vec3,
        knee: Knee,
    ) -> Self {
        let length = root.y;
        let upper = root - Vec3::Y * super::LIMB_REACH;
        let [at, heel, pad] = Paw::joints(length);
        let digitigrade = Paw::applies(key);
        let mid = if digitigrade {
            root + at - Vec3::Y * length
        } else {
            root - Vec3::Y * length * MID
        };
        let thigh = limb.target_entity();
        let mut joint = limb.spawn((
            knee,
            Transform::from_translation(mid - upper),
            Visibility::default(),
        ));
        let mut paw = None;
        if digitigrade {
            joint.with_children(|shin| {
                let mut hock = shin.spawn((
                    PawJoint,
                    Transform::from_translation(heel - at),
                    Visibility::default(),
                ));
                let id = hock.id();
                hock.with_children(|foot| {
                    paw = Some(Paw {
                        hock: id,
                        pad: foot.spawn((
                            PawJoint,
                            Transform::from_translation(pad - heel),
                            Visibility::default(),
                        )).id(),
                    });
                });
            });
            joint.insert(paw.unwrap());
        }
        Self {
            chain: Chain::Leg,
            root,
            upper,
            mid,
            length,
            joints: [figure, thigh, joint.id()],
            paw,
        }
    }

    pub(crate) fn pending(&self, design: &'static str, mesh: usize, primitive: usize) -> Pending {
        Pending {
            key: (design, mesh, primitive),
            rig: *self,
        }
    }
}

#[derive(Component)]
pub(crate) struct PawJoint;

/// Resident and side, as for `Limb`.
#[derive(Component)]
pub(crate) struct Knee(pub usize, pub f32);

#[derive(Component)]
pub(crate) struct Elbow;

/// Machines keep rigid parts; the dragons have their own rig.
pub(crate) fn applies(design: &str) -> bool {
    matches!(
        design,
        "human"
            | "human-b"
            | "human-c"
            | "human-d"
            | "wolf"
            | "wolf-b"
            | "wolf-c"
            | "fox"
            | "fox-b"
            | "fox-c"
            | "lynx"
            | "lynx-b"
            | "lynx-c"
            | "otter"
            | "seal"
    )
}

/// How far down the leg a design's knee is.
pub(crate) fn knee_at(design: &str) -> f32 {
    if Paw::applies(design) { paw::KNEE } else { MID }
}

/// Designs whose torso, arms and legs are one skin in the GLB, weighed by
/// `assets/blender-cast.py`. Their arm and leg parts are joints only.
pub(crate) fn whole(design: &str) -> bool {
    Paw::applies(design) || super::is_human(design) || super::is_coastal(design)
}

/// Every joint a seamless body hangs on and where each rests in the figure's
/// space: pelvis, chest, head, then thigh, knee, hock and pad of the left
/// and the right leg, then upper arm and elbow of each arm. The generator's
/// `Rigging` numbers the joints the same way.
#[derive(Clone)]
pub(crate) struct Frame {
    joints: Vec<Entity>,
    rest: Vec<Vec3>,
}

impl Frame {
    /// Legs and arms are given left (-1) first.
    pub(crate) fn new(spine: &Rig, legs: [&Rig; 2], arms: [&Rig; 2]) -> Self {
        let mut joints = spine.joints.to_vec();
        let mut rest = vec![Vec3::ZERO, Vec3::ZERO, spine.mid];
        for leg in legs {
            let Some(paw) = leg.paw else {
                // A human's straight leg: the shin carries the boot, and the
                // two foot joints of the frame are the knee again.
                joints.extend([leg.joints[1], leg.joints[2], leg.joints[2], leg.joints[2]]);
                rest.extend([leg.upper, leg.mid, leg.mid, leg.mid]);
                continue;
            };
            let [_, heel, pad] = Paw::joints(leg.length);
            let base = leg.root - Vec3::Y * leg.length;
            joints.extend([leg.joints[1], leg.joints[2], paw.hock, paw.pad]);
            rest.extend([leg.upper, leg.mid, base + heel, base + pad]);
        }
        for arm in arms {
            joints.extend([arm.joints[1], arm.joints[2]]);
            rest.extend([arm.upper, arm.mid]);
        }
        Self { joints, rest }
    }

    pub(crate) fn pending(&self, design: &'static str, mesh: usize, primitive: usize) -> Whole {
        Whole {
            key: (design, mesh, primitive),
            frame: self.clone(),
        }
    }
}

/// A primitive of a seamless body, waiting for its GLB to load.
#[derive(Component)]
pub(crate) struct Whole {
    key: (&'static str, usize, usize),
    frame: Frame,
}

/// One of the four numbers a seamless vertex carries in its two UV sets: a
/// joint's index plus a quarter plus half its share, so rounding in the file
/// can never tip a whole share into the neighbouring joint.
pub(crate) fn share(code: f32) -> (u16, f32) {
    let joint = code.floor();
    (joint as u16, ((code - joint - 0.25) * 2.).clamp(0., 1.))
}

/// The tone painted on each vertex of a design's mesh: a grey that
/// multiplies the resident's own colours, so a crease is darker and fur is
/// not one flat colour whatever they wear.
pub(crate) fn tones(source: &Mesh) -> Option<Vec<f32>> {
    Some(match source.attribute(Mesh::ATTRIBUTE_COLOR)? {
        VertexAttributeValues::Float32x4(c) => c.iter().map(|c| c[1]).collect(),
        VertexAttributeValues::Uint16x4(c) => c.iter().map(|c| c[1] as f32 / 65535.).collect(),
        VertexAttributeValues::Unorm16x4(c) => c.iter().map(|c| c[1] as f32 / 65535.).collect(),
        VertexAttributeValues::Unorm8x4(c) => c.iter().map(|c| c[1] as f32 / 255.).collect(),
        VertexAttributeValues::Float32x3(c) => c.iter().map(|c| c[1]).collect(),
        _ => return None,
    })
}

/// The loaded body with its shares read out of the UV sets.
fn seamless(source: &Mesh) -> Option<Mesh> {
    let pairs = |attribute| match source.attribute(attribute)? {
        VertexAttributeValues::Float32x2(pairs) => Some(pairs),
        _ => None,
    };
    let (first, second) = (pairs(Mesh::ATTRIBUTE_UV_0)?, pairs(Mesh::ATTRIBUTE_UV_1)?);
    let (indices, weights): (Vec<_>, Vec<_>) = first
        .iter()
        .zip(second)
        .map(|(a, b)| {
            let shares = [a[0], a[1], b[0], b[1]].map(share);
            let total = shares.iter().map(|s| s.1).sum::<f32>().max(1e-6);
            (shares.map(|s| s.0), shares.map(|s| s.1 / total))
        })
        .unzip();
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_POSITION,
            source.attribute(Mesh::ATTRIBUTE_POSITION)?.clone(),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_NORMAL,
            source.attribute(Mesh::ATTRIBUTE_NORMAL)?.clone(),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_JOINT_INDEX,
            VertexAttributeValues::Uint16x4(indices),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weights);
    if let Some(tones) = tones(source) {
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_COLOR,
            tones.into_iter().map(|t| [t, t, t, 1.]).collect::<Vec<_>>(),
        );
    }
    if let Some(order) = source.indices() {
        mesh.insert_indices(order.clone());
    }
    Some(mesh)
}

#[derive(Resource, Default)]
pub(crate) struct Skins {
    meshes: HashMap<(&'static str, usize, usize), (Handle<Mesh>, Aabb)>,
    binds: HashMap<(&'static str, usize), Handle<SkinnedMeshInverseBindposes>>,
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// The stretch of a limb, from its root joint (0) to its end (1), over
/// which two joints share the cloth: first the hip or shoulder, then the
/// knee or elbow.
fn bands(chain: Chain) -> [(f32, f32); 2] {
    match chain {
        Chain::Spine => [(0.12, 0.65), (0.86, 1.)],
        Chain::Leg => [(-0.04, 0.12), (MID - 0.08, MID + 0.08)],
        Chain::Arm => [(-0.06, 0.12), (MID - 0.09, MID + 0.09)],
    }
}

/// How much of a point `s` of the way down a limb follows the body, the
/// upper joint and the lower joint.
pub(crate) fn shares(chain: Chain, s: f32) -> [f32; 3] {
    let [root, mid] = bands(chain);
    let limb = smooth(root.0, root.1, s);
    let lower = smooth(mid.0, mid.1, s);
    [1. - limb, limb * (1. - lower), limb * lower]
}

/// Where a corner is, which way it faces and the tone painted on it
/// (`assets/blender-cast.py` `shade`), 1 where nothing is.
type Corner = (Vec3, Vec3, f32);

/// Cuts triangles until no edge inside a shared band is longer than
/// `MAX_EDGE`. The choice depends on the edge alone, so both triangles on an
/// edge cut it at the same point and the surface stays closed.
fn refine(
    triangles: Vec<[Corner; 3]>,
    along: impl Fn(Vec3) -> f32,
    chain: Chain,
    paw: bool,
) -> Vec<[Corner; 3]> {
    let cut = |a: Vec3, b: Vec3| {
        let length = a.distance(b);
        let (low, high) = (along(a).min(along(b)), along(a).max(along(b)));
        (length > MAX_EDGE
            && (paw || bands(chain)
                .iter()
                .any(|band| high > band.0 - 0.02 && low < band.1 + 0.02)))
        .then_some(length)
    };
    let mut out = Vec::with_capacity(triangles.len() * 2);
    let mut stack = triangles;
    while let Some(t) = stack.pop() {
        let longest = (0..3)
            .filter_map(|i| cut(t[i].0, t[(i + 1) % 3].0).map(|length| (i, length)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        match longest {
            Some((i, _)) if out.len() + stack.len() < 40_000 => {
                let (j, k) = ((i + 1) % 3, (i + 2) % 3);
                let middle = (
                    (t[i].0 + t[j].0) * 0.5,
                    (t[i].1 + t[j].1).normalize_or(t[i].1),
                    (t[i].2 + t[j].2) * 0.5,
                );
                stack.push([t[i], middle, t[k]]);
                stack.push([middle, t[j], t[k]]);
            }
            _ => out.push(t),
        }
    }
    out
}

/// The rigid part `source`, whose origin is the joint `rig.root`, as a
/// skinned mesh in the figure's space.
fn skinned(source: &Mesh, rig: &Rig, ears: Option<ears::Ears>) -> Option<Mesh> {
    if source.primitive_topology() != PrimitiveTopology::TriangleList {
        return None;
    }
    let positions = source.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let ears = ears.filter(|kind| kind.applies(positions));
    let normals = source
        .attribute(Mesh::ATTRIBUTE_NORMAL)
        .and_then(VertexAttributeValues::as_float3);
    let tones = tones(source);
    let tones = tones.as_deref();
    let corner = |i: usize| -> Option<Corner> {
        let at = Vec3::from_array(*positions.get(i)?) + rig.root;
        let normal = normals
            .and_then(|n| n.get(i))
            .map_or(Vec3::Y, |n| Vec3::from_array(*n));
        Some((at, normal, tones.map_or(1., |t| t[i])))
    };
    let order: Vec<usize> = match source.indices() {
        Some(indices) => indices.iter().collect(),
        None => (0..positions.len()).collect(),
    };
    let triangles = order
        .chunks_exact(3)
        .map(|t| Some([corner(t[0])?, corner(t[1])?, corner(t[2])?]))
        .collect::<Option<Vec<_>>>()?;
    let along = |at: Vec3| match rig.chain {
        // Body and head use the same weights where they overlap at the neck.
        Chain::Spine => 1. + (at.y - rig.mid.y) / rig.length,
        _ => (rig.root.y - at.y) / rig.length,
    };
    let triangles = refine(triangles, along, rig.chain, rig.paw.is_some());
    let corners = triangles.iter().flatten().copied().map(|corner| {
        if rig.paw.is_some() { Paw::shape(rig.length, corner) } else { corner }
    });
    let (indices, weights): (Vec<_>, Vec<_>) = triangles.iter().flatten().map(|(at, ..)| {
        let s = along(*at);
        if rig.paw.is_some() {
            Paw::weights(rig.length, s)
        } else if let Some(kind) = ears {
            let (joint, weights) = kind.weights(*at - rig.mid, shares(rig.chain, s));
            ([0, 1, 2, joint], weights)
        } else {
            let [body, upper, lower] = shares(rig.chain, s);
            ([0, 1, 2, 0], [body, upper, lower, 0.])
        }
    }).unzip();
    Some(
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(
                Mesh::ATTRIBUTE_POSITION,
                corners.clone().map(|c| c.0.to_array()).collect::<Vec<_>>(),
            )
            .with_inserted_attribute(
                Mesh::ATTRIBUTE_NORMAL,
                corners.clone().map(|c| c.1.to_array()).collect::<Vec<_>>(),
            )
            .with_inserted_attribute(
                Mesh::ATTRIBUTE_COLOR,
                corners.clone().map(|c| [c.2, c.2, c.2, 1.]).collect::<Vec<_>>(),
            )
            .with_inserted_attribute(
                Mesh::ATTRIBUTE_JOINT_INDEX,
                VertexAttributeValues::Uint16x4(indices),
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weights),
    )
}

/// Swaps each loaded rigid limb part for its skinned form. Residents of one
/// design share the meshes; only the joints are their own.
pub(crate) fn bind(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut binds: ResMut<Assets<SkinnedMeshInverseBindposes>>,
    mut skins: ResMut<Skins>,
    pending: Query<(Entity, &Pending, &Mesh3d)>,
    seamless_bodies: Query<(Entity, &Whole, &Mesh3d)>,
    spines: Query<&spine::Spine>,
) {
    for (entity, wait, mesh) in &seamless_bodies {
        let built = match skins.meshes.get(&wait.key) {
            Some(built) => built.clone(),
            None => {
                let Some(source) = meshes.get(&mesh.0) else {
                    continue;
                };
                let skin = seamless(source);
                let bounds = skin.as_ref().and_then(bevy::camera::primitives::MeshAabb::compute_aabb);
                let (Some(skin), Some(mut bounds)) = (skin, bounds) else {
                    commands.entity(entity).remove::<Whole>();
                    continue;
                };
                // Room for a stride, a kick or a raised arm.
                bounds.half_extents += bevy::math::Vec3A::splat(0.6);
                let built = (meshes.add(skin), bounds);
                skins.meshes.insert(wait.key, built.clone());
                built
            }
        };
        let inverse = skins
            .binds
            .entry((wait.key.0, wait.key.1))
            .or_insert_with(|| {
                binds.add(SkinnedMeshInverseBindposes::from(
                    wait.frame.rest.iter().map(|at| Mat4::from_translation(-*at)).collect::<Vec<_>>(),
                ))
            })
            .clone();
        commands
            .entity(entity)
            .insert((
                Mesh3d(built.0),
                built.1,
                NoAutoAabb,
                SkinnedMesh {
                    inverse_bindposes: inverse,
                    joints: wait.frame.joints.clone(),
                },
            ))
            .remove::<Whole>();
    }
    for (entity, wait, mesh) in &pending {
        let rig = &wait.rig;
        // Only the head mesh needs the two extra joints.
        let ears = if rig.chain == Chain::Spine && rig.root == rig.mid {
            spines.get(rig.joints[0]).ok().and_then(|s| s.ears)
        } else {
            None
        };
        let roots = ears.map(|(kind, _)| kind.roots());
        let built = match skins.meshes.get(&wait.key) {
            Some(built) => built.clone(),
            None => {
                let Some(source) = meshes.get(&mesh.0) else {
                    continue;
                };
                let Some(skin) = skinned(source, rig, ears.map(|(kind, _)| kind)) else {
                    commands.entity(entity).remove::<Pending>();
                    continue;
                };
                // Bounds in the part's own frame, with room to fold.
                let Some(mut bounds) = bevy::camera::primitives::MeshAabb::compute_aabb(&skin) else {
                    commands.entity(entity).remove::<Pending>();
                    continue;
                };
                bounds.center -= bevy::math::Vec3A::from(rig.root);
                bounds.half_extents += bevy::math::Vec3A::splat(0.35);
                let built = (meshes.add(skin), bounds);
                skins.meshes.insert(wait.key, built.clone());
                built
            }
        };
        let inverse = skins
            .binds
            .entry((wait.key.0, wait.key.1))
            .or_insert_with(|| {
                let mut inverse = vec![
                    Mat4::IDENTITY,
                    Mat4::from_translation(-rig.upper),
                    Mat4::from_translation(-rig.mid),
                ];
                if rig.paw.is_some() {
                    let [_, heel, pad] = Paw::joints(rig.length);
                    let base = rig.root - Vec3::Y * rig.length;
                    inverse.extend([heel, pad].map(|p| Mat4::from_translation(-base - p)));
                }
                if let Some(roots) = roots {
                    inverse.extend(roots.map(|p| Mat4::from_translation(-rig.mid - p)));
                }
                binds.add(SkinnedMeshInverseBindposes::from(inverse))
            })
            .clone();
        commands
            .entity(entity)
            .insert((
                Mesh3d(built.0),
                built.1,
                NoAutoAabb,
                SkinnedMesh {
                    inverse_bindposes: inverse,
                    joints: rig.joints.into_iter()
                        .chain(ears.into_iter().flat_map(|(_, joints)| joints))
                        .chain(rig.paw.into_iter().flat_map(|p| [p.hock, p.pad]))
                        .collect(),
                },
            ))
            .remove::<Pending>();
    }
}

/// How far a standing or seated knee folds for a hip turned `hip` radians
/// (negative lifts the thigh forward). A raised thigh lets the shin hang, so
/// a sitter's feet come down in front of the seat; `drop` is how far the
/// foot may fall below the knee, in shin lengths, before it meets the floor.
pub(crate) fn seated_knee(hip: f32, drop: f32) -> f32 {
    if hip > 0. {
        // A leg drawn back for a kick lifts its heel.
        return (hip * 0.8).min(1.2);
    }
    let fold = ((-hip - 0.35) * 1.36).clamp(0., 1.7);
    // Shin angle from straight down, forward negative.
    let hang = hip + fold;
    let limit = -drop.clamp(0., 1.).acos();
    (hang.min(limit) - hip).max(0.)
}

/// The elbow's fold for a shoulder turned `shoulder` radians (negative
/// raises the arm forward): a loose bend at rest that deepens as the hand
/// comes forward and fades out in a long reach, where a held tool was set
/// against a straight arm.
pub(crate) fn elbow(shoulder: f32) -> f32 {
    let fade = 1. - smooth(0.5, 0.9, shoulder.abs());
    -(0.18 + 0.3 * (-shoulder).clamp(-0.45, 1.)) * fade
}

fn pitch(rotation: Quat) -> f32 {
    let up = rotation * Vec3::Y;
    up.z.atan2(up.y)
}

pub(crate) fn bend(
    feed: Res<crate::Feed>,
    walking: Res<Walking>,
    limbs: Query<&Transform, (With<Limb>, Without<Knee>, Without<Elbow>)>,
    arms: Query<(&Arm, &Transform), (With<Arm>, Without<Knee>, Without<Elbow>)>,
    scales: Option<Res<super::Scales>>,
    mut knees: Query<(&Knee, &ChildOf, Option<&Paw>, &mut Transform), Without<Elbow>>,
    mut feet: Query<
        &mut Transform,
        (With<PawJoint>, Without<Limb>, Without<Arm>, Without<Knee>, Without<Elbow>),
    >,
    mut elbows: Query<(&ChildOf, &mut Transform), (With<Elbow>, Without<Knee>)>,
    folds: Res<super::acting::Folds>,
) {
    for (Knee(id, side), parent, paw, mut knee) in &mut knees {
        let Ok(limb) = limbs.get(parent.parent()) else {
            continue;
        };
        let walking_step = walking.1.get(*id).filter(|_| walking.0.get(*id).copied().unwrap_or(false));
        let fold = if let Some(step) = walking_step {
            step.knee(*side)
        } else if let Some(kick) = crate::field_game::kick(&feed, *id).filter(|k| k.side == *side) {
            kick.knee
        } else {
            // A sitter is lowered 0.35 m at most; keep the feet over that floor.
            let hip_height = scales
                .as_ref()
                .and_then(|s| s.1.get(*id).copied())
                .unwrap_or(0.9);
            let angle = pitch(limb.rotation);
            let shin = hip_height * (1. - MID);
            let knee_height = hip_height - 0.35 - hip_height * MID * angle.cos();
            seated_knee(angle, knee_height / shin)
        };
        let mut bend = fold;
        if let Some(paw) = paw {
            let [lower, hock, pad] = if let Some(step) = walking_step {
                paw::stride(*step, *side)
            } else {
                [fold, 0., 0.]
            };
            bend = lower;
            if let Ok([mut heel, mut toes]) = feet.get_many_mut([paw.hock, paw.pad]) {
                heel.rotation = Quat::from_rotation_x(hock);
                toes.rotation = Quat::from_rotation_x(pad);
            }
        }
        knee.rotation = Quat::from_rotation_x(bend);
    }
    for (parent, mut joint) in &mut elbows {
        if let Ok((Arm(id, side), arm)) = arms.get(parent.parent()) {
            let fold = if *side > 0. && feed.view.poses[*id].umbrella_open {
                crate::activity::UMBRELLA_ELBOW
            } else {
                // A line being acted sets its own fold: a hand to the
                // heart, a fist on the hip.
                folds.blend(*id, *side, elbow(pitch(arm.rotation)))
            };
            joint.rotation = Quat::from_rotation_x(fold);
        }
    }
}

/// Someone standing in talk has their legs solved from hips to planted
/// feet (`stance`): the hip turns, the knee folds, and the leg goes back to
/// hanging straight when they walk off.
pub(crate) fn stand(
    stances: Res<super::stance::Stances>,
    mut rest: Local<HashMap<Entity, f32>>,
    mut limbs: Query<(Entity, &mut Transform), (With<Limb>, Without<Knee>)>,
    mut knees: Query<(&Knee, &ChildOf, Has<Paw>, &mut Transform), Without<Limb>>,
) {
    use super::stance::Bones;
    for (Knee(id, side), parent, paw, mut knee) in &mut knees {
        let Ok((entity, mut limb)) = limbs.get_mut(parent.parent()) else {
            continue;
        };
        // Nothing else ever moves a leg sideways, so the first sight of it
        // is where it hangs.
        let home = *rest.entry(entity).or_insert(limb.translation.x);
        let bones = if paw { Bones::DIGITIGRADE } else { Bones::PLANTIGRADE };
        match stances.leg(*id, *side, bones) {
            Some(leg) => {
                let turn = leg.rotation();
                let centre = turn * Vec3::NEG_Y * super::LIMB_REACH;
                limb.rotation = turn;
                limb.translation = Vec3::new(home + centre.x, super::LIMB_HIP + centre.y, centre.z);
                knee.rotation = Quat::from_rotation_x(leg.knee);
            }
            None if limb.translation.x != home => limb.translation.x = home,
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seamless_body_carries_whole_shares_of_known_joints() {
        for design in crate::cast::DESIGNS.iter().filter(|d| whole(d.key)) {
            assert!(applies(design.key));
            // Humans, the otter and the seal stand on straight legs.
            let human = !Paw::applies(design.key);
            let glb = gltf::Gltf::open(format!("assets/{}", crate::cast::path(design.key))).unwrap();
            let body = design.parts.iter().find(|p| p.role == crate::cast::Role::Body).unwrap();
            let model = glb.meshes().nth(body.mesh).unwrap();
            assert_eq!(model.primitives().count(), body.paint.len());
            let mut used = [false; 15];
            for primitive in model.primitives() {
                let reader = primitive.reader(|_| glb.blob.as_deref());
                let first: Vec<_> = reader.read_tex_coords(0).unwrap().into_f32().collect();
                let second: Vec<_> = reader.read_tex_coords(1).unwrap().into_f32().collect();
                assert_eq!(first.len(), reader.read_positions().unwrap().count());
                for (a, b) in first.iter().zip(&second) {
                    let shares = [a[0], a[1], b[0], b[1]].map(share);
                    let total: f32 = shares.iter().map(|s| s.1).sum();
                    assert!((total - 1.).abs() < 1e-3, "{} {total}", design.key);
                    for (joint, share) in shares {
                        assert!(joint < 15);
                        used[joint as usize] |= share > 0.5;
                    }
                }
            }
            // Every joint leads some part of the body; a human has no
            // hock or pad (joints 5, 6, 9 and 10).
            let led: [bool; 15] = std::array::from_fn(|j| !human || !matches!(j, 5 | 6 | 9 | 10));
            assert_eq!(used, led, "{}", design.key);
            // The limbs are joints only.
            for part in design.parts {
                if matches!(part.role, crate::cast::Role::Arm(_) | crate::cast::Role::Leg(_)) {
                    assert!(part.paint.is_empty());
                }
            }
        }
        assert_eq!(share(3.25), (3, 0.));
        assert_eq!(share(3.75), (3, 1.));
        assert_eq!(share(14.5), (14, 0.5));
    }

    #[test]
    fn each_point_of_a_limb_is_shared_out_whole() {
        for chain in [Chain::Leg, Chain::Arm, Chain::Spine] {
            for i in -20..=120 {
                let s = i as f32 * 0.01;
                let shares = shares(chain, s);
                assert!((shares.iter().sum::<f32>() - 1.).abs() < 1e-6);
                assert!(shares.iter().all(|w| (0. ..=1.).contains(w)));
            }
            if chain == Chain::Spine {
                continue;
            }
            // The cap stays on the body, the thigh on the hip, the foot on the knee.
            assert_eq!(shares(chain, -0.1), [1., 0., 0.]);
            assert_eq!(shares(chain, 0.3), [0., 1., 0.]);
            assert_eq!(shares(chain, 0.9), [0., 0., 1.]);
        }
    }

    #[test]
    fn cutting_keeps_the_surface_and_leaves_short_edges_at_the_joints() {
        // A strip down a leg one metre long, as two triangles.
        let n = Vec3::Z;
        let p = |x: f32, y: f32| (Vec3::new(x, y, 0.), n, 1.);
        let strip = vec![
            [p(0., 1.), p(0., 0.), p(0.1, 0.)],
            [p(0., 1.), p(0.1, 0.), p(0.1, 1.)],
        ];
        let along = |at: Vec3| 1. - at.y;
        let cut = refine(strip, along, Chain::Leg, false);
        let area: f32 = cut
            .iter()
            .map(|t| (t[1].0 - t[0].0).cross(t[2].0 - t[0].0).length() * 0.5)
            .sum();
        assert!((area - 0.1).abs() < 1e-5);
        assert!(cut.len() > 20);
        for t in &cut {
            for i in 0..3 {
                let (a, b) = (t[i].0, t[(i + 1) % 3].0);
                let s = (along(a) + along(b)) * 0.5;
                if (MID - 0.06..MID + 0.06).contains(&s) {
                    assert!(a.distance(b) <= MAX_EDGE + 1e-6);
                }
            }
        }
        // Every cut point on the shared diagonal is used by both sides.
        let on_diagonal = |at: Vec3| (at.x - (1. - at.y) * 0.1).abs() < 1e-6;
        let mut sides = [Vec::new(), Vec::new()];
        for t in &cut {
            let centre = (t[0].0 + t[1].0 + t[2].0) / 3.;
            let side = usize::from(centre.x > (1. - centre.y) * 0.1);
            for c in t {
                if on_diagonal(c.0) {
                    sides[side].push((c.0.y * 1e5).round() as i64);
                }
            }
        }
        for side in &mut sides {
            side.sort();
            side.dedup();
        }
        assert_eq!(sides[0], sides[1]);
    }

    #[test]
    fn a_sitter_folds_the_knee_and_keeps_the_feet_above_the_floor() {
        // Standing: straight. Seated with room below the knee: shin hangs.
        assert_eq!(seated_knee(0., 1.), 0.);
        assert!((seated_knee(-1.32, 1.) - 1.32).abs() < 0.01);
        // A short-legged sitter on the floor keeps the legs out in front.
        let low = seated_knee(-1.32, 0.5);
        assert!(low < 0.4);
        let hang = -1.32 + low;
        assert!(hang.cos() <= 0.5 + 1e-4);
        // The elbow is loose at rest and straight in a long reach.
        assert!(elbow(0.) < -0.1);
        assert_eq!(elbow(-1.2), 0.);
    }
}
