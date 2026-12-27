//! The modelled resident set: one GLB per design under
//! `assets/models/tango/cast/`. The humans, wolves, foxes, cats, otter and
//! seal are built by `assets/blender-cast.py`, which also prints their
//! `cast_data.rs` blocks. They have one seamless body skin (`skin::whole`); their arm
//! and leg parts carry no mesh and only place the joints. Otherwise a design is a handful of rigid parts, each
//! with its origin at its joint, so it hangs on the same entities the block
//! figures use: `Limb` swings the legs, `Arm` the arms, `Sway` idles the head
//! and tail. Flexible tails replace the corresponding rigid primitives and
//! keep their hip sockets and colours. A resident whose design has no file on disk, or who has no
//! design, keeps the block figure from `figure.rs`.
pub(crate) mod acting;
pub(crate) mod brows;
pub(crate) mod dragon;
pub(crate) mod eyes;
pub(crate) mod face;
pub(crate) mod mouth;
pub(crate) mod muzzle;
pub(crate) mod net_stitch;
pub(crate) mod skin;
pub(crate) mod stance;
pub(crate) mod tail;
pub(crate) mod watch_cap;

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
            "human" => -0.122,
            "human-b" => -0.112,
            "human-c" => -0.154,
            "human-d" => -0.203,
            "wolf" => -0.133,
            "fox" => -0.218,
            "fox-c" => -0.238,
            "lynx" => -0.179,
            "wolf-b" => -0.163,
            "lynx-c" => -0.182,
            "wolf-c" => -0.230,
            "fox-b" => -0.123,
            "lynx-b" => -0.117,
            "otter" => -0.153,
            "seal" => -0.223,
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

/// How much of their grown height a resident has reached: a six-year-old
/// stands a little under two thirds of it, a fifteen-year-old nine tenths.
pub(crate) fn growth(person: &sim_core::Person) -> f32 {
    if person.is_child() {
        (0.5 + 0.027 * person.age as f32).clamp(0.6, 0.92)
    } else {
        1.
    }
}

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
        (None, FigureKind::Fox) => ["fox", "fox-c", "fox-b"][line % 3],
        (None, FigureKind::Lynx) => ["lynx", "lynx-b", "lynx-c"][line % 3],
        (None, FigureKind::Otter) => "otter",
        (None, FigureKind::Seal) => "seal",
        (None, FigureKind::Dragon) => {
            // Keep the silhouette with the inherited body and tone line.
            if line % 2 == 0 || dragon::curled(line) {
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
        "dragon" | "dragon-swept" => 0.92 * growth(person),
        _ => growth(person),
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
        "fox-c" => (&[0xb1bac7, 0x939eaf, 0xbfb4ab], 0xfff6e6),
        "lynx-b" => (&[0x2e2d33, 0x6b6f76, 0xc98a4b], 0xe9e4da),
        "lynx-c" => (&[0xd8c7a8, 0xb9a48a, 0x9a9590], 0xf5eee0),
        _ => return None,
    };
    Some((tones[(line / 3) % tones.len()], pale))
}

/// The otter and the seal: short whiskered muzzles, and straight legs
/// like a human's under their seamless skin.
pub(crate) fn is_coastal(key: &str) -> bool {
    matches!(key, "otter" | "seal")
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
    pub body_line: usize,
    pub coat: Handle<StandardMaterial>,
    pub cloth: Handle<StandardMaterial>,
    pub body: Handle<StandardMaterial>,
    pub pale: Handle<StandardMaterial>,
    pub ink: Handle<StandardMaterial>,
    /// A modelled colour and the one this resident wears instead: `trim`.
    pub trim: Option<(u32, u32)>,
    /// The bands at their collar, cuffs and hems: `seam`.
    pub seam: u32,
}

/// The colour every design's seam bands are modelled in
/// (`assets/blender-cast.py` `SEAM`); nobody wears it.
pub(crate) const SEAM: u32 = 0xacce57;

/// The band sewn on where resident `id`'s garments end, in one of the
/// colours of the old seam yarns, clear of what it is sewn to.
pub(crate) fn seam(id: usize, coat: u32, cloth: u32) -> u32 {
    const YARNS: [u32; 7] = [
        0xb5382e, 0x2f5d9a, 0x1f2126, 0xd9a531, 0x6b4a8c, 0x3f7d55, 0xf0e8d6,
    ];
    pick(&YARNS, id, 0x5ea3, &[coat, cloth])
}

/// Legs hang from `Limb`, which `animate` moves as if the hip were 0.7 m up
/// with the limb's centre 0.35 m below it. A mount shifts that frame to the
/// design's own hip, and the mesh sits 0.35 m above the limb's centre, so the
/// leg turns about its modelled hip joint whatever its length.
/// The one garment of a design that each resident owns in a colour of their
/// own: the scarf, the padded vest or the stripes of the jumper. Given as
/// the colour it was modelled in and the colours it comes in.
fn garment(key: &str) -> Option<(u32, &'static [u32])> {
    const SCARVES: &[u32] = &[
        0xb0453a, 0xe6dcc6, 0xd2a23c, 0x2f7f86, 0x7a4a6e, 0x6f8a4a, 0x7fa3c2, 0x2f3340, 0x923f31,
    ];
    const VESTS: &[u32] = &[
        0x4a4038, 0x3a3d45, 0x6a4a3a, 0x2f4a52, 0x5a3a44, 0x46523a, 0x34405a, 0x8a6a3c,
        0xb9a27a, 0x9a4a3a, 0x232830,
    ];
    const STRIPES: &[u32] = &[
        0xefe6d2, 0x2b2e36, 0xa8433a, 0x2d5f6b, 0xd9b64e, 0x4d5a3c,
    ];
    Some(match key {
        "wolf" => (0xb0453a, SCARVES),
        "fox-b" | "human-b" => (0xe6dcc6, SCARVES),
        "lynx" | "otter" => (0x4a4038, VESTS),
        "lynx-c" => (0x923f31, SCARVES),
        "human" => (0x3a3d45, VESTS),
        "wolf-b" | "fox-c" | "human-d" | "seal" => (0xefe6d2, STRIPES),
        "lynx-b" => (0x2b2e36, STRIPES),
        _ => return None,
    })
}

/// How far apart two colours look, 0 to about 1.7.
fn apart(a: u32, b: u32) -> f32 {
    let part = |c: u32, shift: u32| ((c >> shift) & 0xff) as f32 / 255.;
    let d = |shift: u32| part(a, shift) - part(b, shift);
    (d(16) * d(16) + d(8) * d(8) + d(0) * d(0)).sqrt()
}

/// One of `colours` for resident `id`, stepping on from their own pick until
/// it stands out from everything in `against`.
fn pick(colours: &[u32], id: usize, salt: u64, against: &[u32]) -> u32 {
    let mixed = ((id as u64 ^ salt).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40) as usize;
    (0..colours.len())
        .map(|step| colours[(mixed + step) % colours.len()])
        .find(|c| against.iter().all(|other| apart(*c, *other) > CLEAR))
        .unwrap_or(colours[mixed % colours.len()])
}

/// The least distance, by `apart`, between two garments worn together.
const CLEAR: f32 = 0.22;

/// The trousers, shorts or dungarees resident `id` wears with `coat`.
pub(crate) fn cloth(id: usize, coat: u32) -> u32 {
    const CLOTH: [u32; 8] = [
        crate::figure::CLOTH,
        0x3b4654,
        0x5d6b7a,
        0x5a4a38,
        0x4d5440,
        0x6b6258,
        0x33363c,
        0x7a5a40,
    ];
    pick(&CLOTH, id, 0xc107, &[coat])
}

/// The modelled colour of the design's own garment and the colour resident
/// `id` has it in, chosen to show against their coat and trousers.
pub(crate) fn trim(key: &str, id: usize, coat: u32, cloth: u32) -> Option<(u32, u32)> {
    let (modelled, colours) = garment(key)?;
    Some((modelled, pick(colours, id, 0x7a1e, &[coat, cloth])))
}

// Alternate torsos in Blender object-name order (including the "-body" suffix).
const DECK_FILE: &str = "deck-coats";
const DECK_FITS: [&str; 12] = [
    "fox-b", "fox", "human-b", "human", "human-c", "human-d",
    "lynx-b", "lynx", "lynx-c", "wolf-b", "wolf", "wolf-c",
];
const DECK_PAINT: &[Paint] = &[
    Paint::Hex(0xd99a41),
    Paint::Hex(0xeee0bd),
    Paint::Slot(Slot::Body),
    Paint::Slot(Slot::Cloth),
    Paint::Slot(Slot::Coat),
];

fn deck_fit(key: &str, id: usize) -> Option<usize> {
    // A personal choice independent of the family's inherited build.
    let mixed = (id as u64 ^ 0xdee1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    if mixed >> 62 == 0 {
        DECK_FITS.iter().position(|&fit| fit == key)
    } else {
        None
    }
}

pub(crate) const LIMB_HIP: f32 = 0.7;
pub(crate) const LIMB_REACH: f32 = 0.35;

/// Spawn resident `id` as `design`. Returns the root, the right arm, to
/// which the caller attaches the tools, and the left arm, if the design has
/// one, from which a shopping bag hangs, and the chest for worn gear.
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
) -> (Entity, Entity, Option<Entity>, Entity) {
    let mut right_arm = Entity::PLACEHOLDER;
    let mut left_arm = None;
    let brow = match eyes::brow_tint(design.key) {
        Some(tint) => Some((Paint::Hex(tint), is_human(design.key))),
        None => None,
    };
    let cap = watch_cap::fit(design.key, id)
        .filter(|_| on_disk(watch_cap::FILE))
        .map(|fit| (fit, mat(0xfff0cf)));
    // A deck coat is a torso alone: a seamless body cannot wear one yet.
    let deck = deck_fit(design.key, id)
        .filter(|_| on_disk(DECK_FILE) && !skin::whole(design.key));
    // The inside of a mouth, its teeth and its tongue.
    let mouth_paint = [mat(0x4a1c26), mat(0xf6efdc), mat(0xd9707c)];
    let sunbeam = (design.key == "tanny").then(|| crate::sunbeam::Kit::load(server, mat));
    let mut paint = |p: &Paint| match p {
        Paint::Slot(Slot::Coat) => dress.coat.clone(),
        Paint::Slot(Slot::Cloth) => dress.cloth.clone(),
        Paint::Slot(Slot::Body) => dress.body.clone(),
        Paint::Slot(Slot::Pale) => dress.pale.clone(),
        Paint::Slot(Slot::Ink) => dress.ink.clone(),
        Paint::Hex(SEAM) => mat(dress.seam),
        Paint::Hex(c) => mat(match dress.trim {
            Some((modelled, own)) if modelled == *c => own,
            _ => *c,
        }),
    };
    if let Some(key) = dragon::rigged_key(design.key, dress.body_line).filter(|key| on_disk(key)) {
        let (root, right, left) = dragon::spawn(
            commands, server, base, id, design, scale, dress, key, &mut paint,
        );
        return (root, right, left, root);
    }
    let mut chest = Entity::PLACEHOLDER;
    let flex = tail::flexible(design.key);
    let pieces: Vec<_> = design
        .parts
        .iter()
        .filter(|piece| !flex || piece.role != Role::Tail)
        .map(|piece| {
            // Use the source file and mesh together for the skin cache as well.
            let (source, mesh, paints) = match (piece.role, deck) {
                (Role::Body, Some(fit)) => (DECK_FILE, fit, DECK_PAINT),
                _ => (design.key, piece.mesh, piece.paint),
            };
            let file = path(source);
            let prims: Vec<(Handle<Mesh>, Handle<StandardMaterial>)> = paints
                .iter()
                .enumerate()
                .map(|(primitive, p)| {
                    let label = GltfAssetLabel::Primitive {
                        mesh,
                        primitive,
                    };
                    (server.load(label.from_asset(file.clone())), paint(p))
                })
                .collect();
            (piece, source, mesh, prims)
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
            let figure = c.target_entity();
            let skinned = skin::applies(design.key);
            let spine = skinned.then(|| skin::spine::spawn(c, design));
            chest = spine.map_or(figure, |rig| rig.joints[1]);
            let whole = skinned && skin::whole(design.key);
            let mut limbs: Vec<(Role, skin::Rig)> = Vec::new();
            for (piece, source, index, prims) in &pieces {
                let pivot = Vec3::from_array(piece.pivot);
                let meshes =
                    |parent: &mut ChildSpawnerCommands, at: Vec3, rig: Option<skin::Rig>| {
                        for (primitive, (mesh, material)) in prims.iter().enumerate() {
                            // The fitted mouth replaces the sculpted smile.
                            if skinned && piece.role == Role::Head
                                && mouth::lips(design.key).map(Paint::Hex) == Some(piece.paint[primitive])
                            {
                                continue;
                            }
                            let mut entity = parent.spawn((
                                Mesh3d(mesh.clone()),
                                MeshMaterial3d(material.clone()),
                                Transform::from_translation(at),
                            ));
                            // The head joint already carries the brow. Keep its
                            // local transform free to lift it independently.
                            if piece.role == Role::Head && skinned
                                && let Some((paint, human)) = brow
                                && piece.paint[primitive] == paint
                            {
                                entity.insert(eyes::BrowMesh(id, design.key));
                                if human {
                                    entity.insert(MeshMaterial3d(dress.pale.clone()));
                                }
                                continue;
                            }
                            if stitch {
                                entity.insert(net_stitch::RigidMesh(id));
                            }
                            if let Some(rig) = rig {
                                entity.insert(rig.pending(source, *index, primitive));
                            }
                            if piece.role == Role::Head
                                && skinned
                                && eyes::iris(design.key).map(Paint::Hex) == Some(piece.paint[primitive])
                            {
                                let white = piece.paint.iter()
                                    .position(|p| *p == Paint::Hex(eyes::WHITE))
                                    .map(|i| prims[i].0.clone());
                                let fur = piece.paint.iter()
                                    .position(|p| *p == Paint::Slot(Slot::Body))
                                    .map(|i| prims[i].0.clone());
                                if let (Some(white), Some(fur)) = (white, fur) {
                                    entity.with_children(|eye| {
                                        eyes::spawn(eye, id, design.key, mesh, &white, &fur, &dress.body, &dress.ink);
                                    });
                                }
                            }
                        }
                    };
                match piece.role {
                    // A seamless body waits for the joints of its limbs.
                    Role::Body if whole => {}
                    Role::Body => {
                        meshes(c, pivot, spine);
                        if let Some(kit) = &sunbeam {
                            kit.back(c, id);
                        }
                    }
                    Role::Head if skinned => {
                        let mut rig = spine.unwrap();
                        rig.root = pivot;
                        c.commands().entity(rig.joints[2]).with_children(|head| {
                            meshes(head, Vec3::ZERO, Some(rig));
                            muzzle::spawn(head, id, design.key, piece, prims, &dress.ink, &mouth_paint);
                            if let Some((fit, cream)) = &cap {
                                watch_cap::spawn(head, server, id, *fit, [cream.clone(), dress.coat.clone()]);
                            }
                        });
                    }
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
                        moving.with_children(|part| {
                            meshes(part, Vec3::ZERO, None);
                            if let (Some(kit), Role::Head) = (&sunbeam, piece.role) {
                                kit.head(part, id);
                            }
                        });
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
                                    let rig = skinned.then(|| skin::Rig::leg(
                                        limb, figure, design.key, pivot, skin::Knee(id, diagonal),
                                    ));
                                    limbs.extend(rig.map(|rig| (piece.role, rig)));
                                    meshes(limb, Vec3::Y * LIMB_REACH, rig);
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
                                    joints: [chest, arm.target_entity(), elbow],
                                    paw: None,
                                }
                            });
                            limbs.extend(rig.map(|rig| (piece.role, rig)));
                            meshes(arm, Vec3::ZERO, rig);
                        });
                        if skinned {
                            arm.insert(ChildOf(chest));
                        }
                        if side > 0. {
                            right_arm = holds;
                        } else {
                            left_arm = Some(holds);
                        }
                    }
                }
            }
            let rig = |role| limbs.iter().find(|(r, _)| *r == role).map(|(_, rig)| rig);
            if whole
                && let (Some(spine), Some(left), Some(right), Some(arm_left), Some(arm_right)) =
                    (spine, rig(Role::Leg(-1.)), rig(Role::Leg(1.)), rig(Role::Arm(-1.)), rig(Role::Arm(1.)))
                && let Some((_, source, index, prims)) = pieces.iter().find(|p| p.0.role == Role::Body)
            {
                let frame = skin::Frame::new(&spine, [left, right], [arm_left, arm_right]);
                for (primitive, (mesh, material)) in prims.iter().enumerate() {
                    let mut entity = c.spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(material.clone()),
                        Transform::IDENTITY,
                        frame.pending(source, *index, primitive),
                    ));
                    if stitch {
                        entity.insert(net_stitch::RigidMesh(id));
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
    (root, right_arm, left_arm, chest)
}

#[cfg(test)]
mod dress_tests {
    use super::*;

    #[test]
    fn all_three_dragon_skins_appear_on_the_island() {
        let sim = sim_core::Sim::new(42, sim_core::ISLAND);
        let data = &sim.state().data;
        let mut skins = std::collections::BTreeSet::new();
        for person in &data.people {
            let kind = crate::figure::resident_kind(data, person);
            if kind == FigureKind::Dragon && person.machine.is_none() {
                let (design, _) = design_for(person, kind).unwrap();
                let line = person.body_tone_source();
                skins.insert(dragon::rigged_key(design.key, line).unwrap());
            }
        }
        assert_eq!(skins, ["dragon-rigged", "dragon-swept-rigged", "dragon-curled-rigged"].into());
    }

    #[test]
    fn all_three_fox_builds_appear_on_the_island() {
        let sim = sim_core::Sim::new(42, sim_core::ISLAND);
        let data = &sim.state().data;
        let mut builds = std::collections::BTreeSet::new();
        for person in &data.people {
            let kind = crate::figure::resident_kind(data, person);
            if kind == FigureKind::Fox {
                let (design, _) = design_for(person, kind).unwrap();
                assert!(skin::applies(design.key) && tail::flexible(design.key));
                builds.insert(design.key);
            }
        }
        assert_eq!(builds, ["fox", "fox-b", "fox-c"].into());
    }

    #[test]
    fn deck_coats_match_the_spine_rigs_and_paint_order() {
        let glb = gltf::binary::Glb::from_slice(include_bytes!(
            "../assets/models/tango/cast/deck-coats.glb"
        )).unwrap();
        let doc: serde_json::Value = serde_json::from_slice(&glb.json).unwrap();
        let meshes = doc["meshes"].as_array().unwrap();
        assert_eq!(meshes.len(), DECK_FITS.len());
        for (key, mesh) in DECK_FITS.iter().zip(meshes) {
            assert!(skin::applies(key));
            assert_eq!(mesh["name"], format!("{key}-body"));
            let prims = mesh["primitives"].as_array().unwrap();
            assert_eq!(prims.len(), DECK_PAINT.len());
            for (prim, paint) in prims.iter().zip(DECK_PAINT) {
                let i = prim["material"].as_u64().unwrap() as usize;
                let name = doc["materials"][i]["name"].as_str().unwrap();
                let expected = match paint {
                    Paint::Hex(c) => format!("hex:{c:06x}"),
                    Paint::Slot(slot) => format!("slot:{slot:?}").to_lowercase(),
                };
                assert_eq!(name.split('.').next().unwrap(), expected);
            }
        }
    }

    #[test]
    fn every_garment_is_painted_on_its_design_and_not_on_the_face() {
        for design in DESIGNS {
            let Some((modelled, colours)) = garment(design.key) else {
                continue;
            };
            assert!(colours.contains(&modelled), "{}", design.key);
            let wears = |piece: &Piece| piece.paint.contains(&Paint::Hex(modelled));
            assert!(design.parts.iter().any(wears), "{}", design.key);
            let face = design
                .parts
                .iter()
                .filter(|piece| piece.role == Role::Head)
                .any(wears);
            assert!(!face, "{} would repaint its face", design.key);
        }
    }

    #[test]
    fn clothes_differ_between_residents_and_show_against_each_other() {
        let mut seen = std::collections::BTreeSet::new();
        for id in 0..400 {
            let coat = crate::style::COATS[id % crate::style::COATS.len()];
            let cloth = cloth(id, coat);
            assert!(apart(cloth, coat) > CLEAR, "{id}: {cloth:06x} {coat:06x}");
            for key in ["wolf", "lynx", "wolf-b", "human-d", "lynx-b", "seal"] {
                let (_, own) = trim(key, id, coat, cloth).unwrap();
                assert!(apart(own, coat) > CLEAR, "{key} {id}");
                assert!(apart(own, cloth) > CLEAR, "{key} {id}");
                seen.insert((key, own));
            }
            seen.insert(("cloth", cloth));
        }
        let count = |key| seen.iter().filter(|(k, _)| *k == key).count();
        assert!(count("cloth") >= 6);
        assert!(count("wolf") >= 6);
        assert!(count("lynx") >= 5);
        assert!(count("wolf-b") >= 4);
        assert!(trim("fox", 3, 0, 0).is_none());
    }
}
