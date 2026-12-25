//! The modelled resident set: one GLB per design under
//! `assets/models/tango/cast/`. The humans, wolf, fox and lynx are built by
//! `assets/blender-cast.py`, which also prints their `cast_data.rs` blocks. A design is a handful of rigid parts, each
//! with its origin at its joint, so it hangs on the same entities the block
//! figures use: `Limb` swings the legs, `Arm` the arms, `Sway` idles the head
//! and tail. Flexible tails replace the corresponding rigid primitives and
//! keep their hip sockets and colours. A resident whose design has no file on disk, or who has no
//! design, keeps the block figure from `figure.rs`.
pub(crate) mod dragon;
pub(crate) mod net_stitch;
pub(crate) mod skin;
pub(crate) mod tail;

use crate::figure::{FigureKind, Slot};
use crate::scene::{Base, Figure, Limb, Sway};
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Role {
    Body,
    Head,
    Tail,
    /// Side: -1 or 1, as for `Limb` and `Arm`.
    Leg(f32),
    Arm(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Paint {
    /// Dressed per resident, like the block figure's parts.
    Slot(Slot),
    /// A colour that belongs to the design itself.
    Hex(u32),
}

pub(crate) struct Piece {
    pub role: Role,
    /// Index of the part's mesh in the GLB; its primitives follow `paint`.
    pub mesh: usize,
    /// The part's joint in the figure's space: metres, Y up, facing +Z.
    pub pivot: [f32; 3],
    pub paint: &'static [Paint],
}

pub(crate) struct Design {
    pub key: &'static str,
    #[allow(dead_code)]
    pub triangles: u32,
    /// Height of the highest point (ear, horn or crest tip) above the soles.
    pub top: f32,
    /// Where the hand holds a tool, from the shoulder.
    pub hand: [f32; 3],
    pub parts: &'static [Piece],
}

impl Design {
    /// The right shoulder joint.
    pub(crate) fn shoulder(&self) -> [f32; 3] {
        self.parts
            .iter()
            .find(|p| p.role == Role::Arm(1.))
            .map_or([0.25, 1.4, 0.], |p| p.pivot)
    }

    /// How far back the body's coat reaches behind the shoulders, at pack
    /// height: the backmost point of the body mesh in each GLB (read from
    /// its bounds), so a backpack rests on the cloth instead of floating
    /// off a slim back or sinking into a deep one.
    pub(crate) fn back(&self) -> f32 {
        match self.key {
            "human" => -0.129,
            "human-b" => -0.112,
            "human-c" => -0.16,
            "human-d" => -0.131,
            "wolf" => -0.116,
            "fox" => -0.145,
            "lynx" => -0.161,
            "wolf-b" => -0.153,
            "lynx-c" => -0.169,
            "wolf-c" => -0.134,
            "fox-b" | "lynx-b" => -0.13,
            "otter" => -0.133,
            "seal" => -0.182,
            _ => self.shoulder()[2] - 0.2,
        }
    }
}

pub(crate) use crate::cast_data::DESIGNS;

/// Base world scale and local hip height by resident id, before any
/// overview-only enlargement. A missing scale denotes a block figure.
#[derive(Resource, Default)]
pub struct Scales(pub Vec<Option<f32>>, pub Vec<f32>);

/// Top height for the three humanoid-scale Icon designs, including crests.
/// Fixed zoom scale means map overview never inflates them back into giants.
/// The crest is part of that top, so the body of a roughly ten-foot Icon
/// needs about 30% more than 3.05 to read as a giant beside a resident.
const ICON_HEIGHT: f32 = 3.95;
/// Mica is a working four-legged delivery/relay crawler, not one of the
/// humanoid-scale Icons the player wanted reduced.
const RELAY_HEIGHT: f32 = 4.5;

/// Which design a resident wears, and the scale it is drawn at.
///
/// Beast-folk follow their authored body kind, and are modelled at their own
/// height, so they are drawn as built. The Icons are named designs: Tanny's
/// own references give the raven-like Sunbeam. Spindle is the armored
/// dragon-shaped amphibious salvage frame, separate from the organic base.
/// Jetty is the winged canine rapid-response airframe.
pub(crate) fn design_for(
    person: &sim_core::Person,
    kind: FigureKind,
) -> Option<(&'static Design, f32)> {
    let platform = person.machine.as_ref().map(|m| m.platform.as_str());
    let line = person.body_tone_source();
    let key = match (platform, kind) {
        (Some(p), _) if p.contains("Sunbeam") => "tanny",
        (Some(p), _) if p.contains("amphibious") => "spindle",
        (Some("doglike interceptor"), _) => "jetty",
        (Some("relay crawler"), _) => "mica",
        (Some(_), _) => return None,
        (None, FigureKind::Human) => ["human", "human-b", "human-c", "human-d"][line % 4],
        // Several characters share a kind: which one runs in the family.
        (None, FigureKind::Wolf) => ["wolf", "wolf-b", "wolf-c"][line % 3],
        (None, FigureKind::Fox) => ["fox", "fox-b"][line % 2],
        (None, FigureKind::Lynx) => ["lynx", "lynx-b", "lynx-c"][line % 3],
        (None, FigureKind::Otter) => "otter",
        (None, FigureKind::Seal) => "seal",
        (None, FigureKind::Dragon) => {
            // Keep the silhouette with the inherited body and tone line.
            if person.body_tone_source() % 2 == 0 {
                "dragon"
            } else {
                "dragon-swept"
            }
        }
        (None, FigureKind::Machine | FigureKind::Beast) => return None,
    };
    let design = DESIGNS.iter().find(|d| d.key == key)?;
    let scale = match key {
        "tanny" | "spindle" | "jetty" => ICON_HEIGHT / design.top,
        "mica" => RELAY_HEIGHT / design.top,
        "dragon" | "dragon-swept" => 0.92,
        _ => 1.,
    };
    Some((design, scale))
}

/// The fur of a design that has its own colouring rather than its kind's:
/// the natural tones one of which a family line wears, and the pale patch.
pub(crate) fn fur(key: &str, line: usize) -> Option<(u32, u32)> {
    let (tones, pale): (&[u32], u32) = match key {
        "wolf-b" => (&[0x9a6b42, 0x7a5236, 0xb58a5c], 0xe8d5b0),
        "wolf-c" => (&[0x3a3c42, 0x4a4340], 0xb9bcc0),
        "fox-b" => (&[0x4a4648, 0x5d5148], 0xd8d4cc),
        "lynx-b" => (&[0x2e2d33, 0x6b6f76, 0xc98a4b], 0xe9e4da),
        "lynx-c" => (&[0xd8c7a8, 0xb9a48a, 0x9a9590], 0xf5eee0),
        _ => return None,
    };
    Some((tones[(line / 3) % tones.len()], pale))
}

/// True for the human designs, whose `Pale` slot is their hair.
pub(crate) fn is_human(key: &str) -> bool {
    key.starts_with("human")
}

/// The hair a human family line wears: mostly dark, some brown, red, fair
/// and grey. Mixed apart from the design choice, so the same cut comes in
/// several colours.
pub(crate) fn hair(line: usize) -> u32 {
    const HAIR: [u32; 8] = [
        0x231f22, 0x2e2420, 0x4a3324, 0x6b4a2e, 0x8a4a2a, 0xb08a52, 0x1b1a1e, 0x9a9794,
    ];
    let mixed = (line as u64 ^ 0x51ed).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40;
    HAIR[mixed as usize % HAIR.len()]
}

/// Follow is a close observation mode even when the user zooms out.
/// Only the free overview gets size amplification; Icons never grow.
pub(crate) fn ground_scale(base: f32, span: f32, icon: bool, follow: bool) -> f32 {
    if icon || follow {
        base
    } else {
        base * (span / 90.).max(1.).powf(0.75).min(7.)
    }
}

pub(crate) fn is_sunbeam(person: &sim_core::Person) -> bool {
    person
        .machine
        .as_ref()
        .is_some_and(|m| m.platform.contains("Sunbeam"))
}

pub(crate) fn is_relay_crawler(person: &sim_core::Person) -> bool {
    person
        .machine
        .as_ref()
        .is_some_and(|m| m.platform == "relay crawler")
}

fn path(key: &str) -> String {
    format!("models/tango/cast/{key}.glb")
}

/// True when the design's file is where the asset server will look for it
/// (the same roots Bevy tries, in its order).
pub(crate) fn on_disk(key: &str) -> bool {
    let roots = [
        std::env::var_os("BEVY_ASSET_ROOT").map(std::path::PathBuf::from),
        std::env::var_os("CARGO_MANIFEST_DIR").map(std::path::PathBuf::from),
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf())),
    ];
    roots
        .into_iter()
        .flatten()
        .next()
        .is_some_and(|root| root.join("assets").join(path(key)).is_file())
}

/// False under `--no-cast`, which keeps every resident a block figure.
pub(crate) fn enabled() -> bool {
    !std::env::args().any(|a| a == "--no-cast")
}

/// The colours a resident brings to a design's slots.
pub(crate) struct Dress {
    pub coat: Handle<StandardMaterial>,
    pub cloth: Handle<StandardMaterial>,
    pub body: Handle<StandardMaterial>,
    pub pale: Handle<StandardMaterial>,
    pub ink: Handle<StandardMaterial>,
}

/// Legs hang from `Limb`, which `animate` moves as if the hip were 0.7 m up
/// with the limb's centre 0.35 m below it. A mount shifts that frame to the
/// design's own hip, and the mesh sits 0.35 m above the limb's centre, so the
/// leg turns about its modelled hip joint whatever its length.
const LIMB_HIP: f32 = 0.7;
const LIMB_REACH: f32 = 0.35;

/// Spawn resident `id` as `design`. Returns the root, the right arm, to
/// which the caller attaches the tools, and the left arm, if the design has
/// one, from which a shopping bag hangs.
pub(crate) fn spawn(
    commands: &mut Commands,
    server: &AssetServer,
    mat: &mut dyn FnMut(u32) -> Handle<StandardMaterial>,
    base: &Handle<Mesh>,
    id: usize,
    design: &'static Design,
    scale: f32,
    dress: &Dress,
    stitch: bool,
) -> (Entity, Entity, Option<Entity>) {
    let mut right_arm = Entity::PLACEHOLDER;
    let mut left_arm = None;
    let file = path(design.key);
    let mut paint = |p: &Paint| match p {
        Paint::Slot(Slot::Coat) => dress.coat.clone(),
        Paint::Slot(Slot::Cloth) => dress.cloth.clone(),
        Paint::Slot(Slot::Body) => dress.body.clone(),
        Paint::Slot(Slot::Pale) => dress.pale.clone(),
        Paint::Slot(Slot::Ink) => dress.ink.clone(),
        Paint::Hex(c) => mat(*c),
    };
    if let Some(key) = dragon::rigged_key(design.key).filter(|key| on_disk(key)) {
        return dragon::spawn(
            commands, server, base, id, design, scale, dress, key, &mut paint,
        );
    }
    let flex = tail::flexible(design.key);
    let pieces: Vec<(&Piece, Vec<(Handle<Mesh>, Handle<StandardMaterial>)>)> = design
        .parts
        .iter()
        .filter(|piece| !flex || piece.role != Role::Tail)
        .map(|piece| {
            let prims = piece
                .paint
                .iter()
                .enumerate()
                .map(|(primitive, p)| {
                    let label = GltfAssetLabel::Primitive {
                        mesh: piece.mesh,
                        primitive,
                    };
                    (server.load(label.from_asset(file.clone())), paint(p))
                })
                .collect();
            (piece, prims)
        })
        .collect();
    let root = commands
        .spawn((
            Figure(id),
            Transform::from_scale(Vec3::splat(scale)),
            Visibility::default(),
        ))
        .with_children(|c| {
            // The activity ring under the feet, as for the block figures.
            c.spawn((
                Base(id),
                Mesh3d(base.clone()),
                MeshMaterial3d(dress.coat.clone()),
                crate::scene::activity_marker_transform(),
                bevy::light::NotShadowCaster,
            ));
            for (piece, prims) in &pieces {
                let pivot = Vec3::from_array(piece.pivot);
                let meshes = |parent: &mut ChildSpawnerCommands, at: Vec3| {
                    for (mesh, material) in prims {
                        let mut entity = parent.spawn((
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(material.clone()),
                            Transform::from_translation(at),
                        ));
                        if stitch {
                            entity.insert(net_stitch::RigidMesh(id));
                        }
                    }
                };
                // An arm or leg: drawn rigid until its file has loaded, then
                // skinned over `rig` (see `skin`).
                let figure = c.target_entity();
                let skinned = skin::applies(design.key);
                let limb_meshes =
                    |parent: &mut ChildSpawnerCommands, at: Vec3, rig: Option<skin::Rig>| {
                        for (primitive, (mesh, material)) in prims.iter().enumerate() {
                            let mut entity = parent.spawn((
                                Mesh3d(mesh.clone()),
                                MeshMaterial3d(material.clone()),
                                Transform::from_translation(at),
                            ));
                            if stitch {
                                entity.insert(net_stitch::RigidMesh(id));
                            }
                            if let Some(rig) = rig {
                                entity.insert(rig.pending(design.key, piece.mesh, primitive));
                            }
                        }
                    };
                match piece.role {
                    Role::Body => meshes(c, pivot),
                    Role::Head | Role::Tail => {
                        let amp = if piece.role == Role::Tail {
                            [0.03, 0.006]
                        } else {
                            [0., 0.008]
                        };
                        let mut moving = c.spawn((
                            Sway {
                                id,
                                amp,
                                home: pivot,
                            },
                            Transform::from_translation(pivot),
                            Visibility::default(),
                        ));
                        if design.key == "tanny" && piece.role == Role::Head {
                            moving.insert(crate::scene::SunbeamHead);
                        } else if design.key == "mica" && piece.role == Role::Head {
                            moving.insert(crate::scene::RelayDish);
                        }
                        if matches!(design.key, "dragon" | "dragon-swept")
                            && piece.role == Role::Tail
                        {
                            moving.insert(crate::scene::DragonTail);
                        }
                        moving.with_children(|part| meshes(part, Vec3::ZERO));
                    }
                    Role::Leg(side) => {
                        let diagonal = if design.key == "mica" && pivot.z < 0. {
                            -side
                        } else {
                            side
                        };
                        c.spawn((
                            Transform::from_xyz(0., pivot.y - LIMB_HIP, pivot.z),
                            Visibility::default(),
                        ))
                        .with_children(|mount| {
                            mount
                                .spawn((
                                    Limb(id, diagonal),
                                    Transform::from_xyz(pivot.x, LIMB_HIP - LIMB_REACH, 0.),
                                    Visibility::default(),
                                ))
                                .with_children(|limb| {
                                    // The knee, halfway down to the sole.
                                    let drop = Vec3::Y * pivot.y * skin::MID;
                                    let rig = skinned.then(|| skin::Rig {
                                        chain: skin::Chain::Leg,
                                        root: pivot,
                                        upper: pivot - Vec3::Y * LIMB_REACH,
                                        mid: pivot - drop,
                                        length: pivot.y,
                                        joints: [
                                            figure,
                                            limb.target_entity(),
                                            limb.spawn((
                                                skin::Knee(id, diagonal),
                                                Transform::from_translation(
                                                    Vec3::Y * LIMB_REACH - drop,
                                                ),
                                                Visibility::default(),
                                            ))
                                            .id(),
                                        ],
                                    });
                                    limb_meshes(limb, Vec3::Y * LIMB_REACH, rig);
                                });
                        });
                    }
                    Role::Arm(side) => {
                        let mut arm = c.spawn((
                            crate::activity::Arm(id, side),
                            Transform::from_translation(pivot),
                            Visibility::default(),
                        ));
                        if design.key == "mica" {
                            arm.insert(crate::activity::RelayArm);
                        }
                        // Whatever the hand holds hangs from the forearm, on a
                        // mount that rests in the arm's own frame.
                        let mut holds = arm.id();
                        arm.with_children(|arm| {
                            let reach = Vec3::from_array(design.hand) * skin::MID;
                            let rig = skinned.then(|| {
                                let mut elbow = arm.spawn((
                                    skin::Elbow,
                                    Transform::from_translation(reach),
                                    Visibility::default(),
                                ));
                                elbow.with_children(|forearm| {
                                    holds = forearm
                                        .spawn((
                                            Transform::from_translation(-reach),
                                            Visibility::default(),
                                        ))
                                        .id();
                                });
                                let elbow = elbow.id();
                                skin::Rig {
                                    chain: skin::Chain::Arm,
                                    root: pivot,
                                    upper: pivot,
                                    mid: pivot + reach,
                                    length: design.hand[1].abs().max(0.1),
                                    joints: [figure, arm.target_entity(), elbow],
                                }
                            });
                            limb_meshes(arm, Vec3::ZERO, rig);
                        });
                        if side > 0. {
                            right_arm = holds;
                        } else {
                            left_arm = Some(holds);
                        }
                    }
                }
            }
        })
        .id();
    if flex && let Some(part) = design.parts.iter().find(|p| p.role == Role::Tail) {
        tail::spawn(
            commands, root, id, design.key, part.pivot.into(),
            part.paint.iter().map(paint).collect(),
        );
    }
    if stitch {
        net_stitch::spawn(commands, server, root, id, dress);
    }
    (root, right_arm, left_arm)
}
