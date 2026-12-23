//! The modelled resident set: one GLB per design under
//! `assets/models/tango/cast/`, built by `scripts/blender-cast.py` (see
//! `docs/visual/cast/README.md`). A design is a handful of rigid parts, each
//! with its origin at its joint, so it hangs on the same entities the block
//! figures use: `Limb` swings the legs, `Arm` the arms, `Sway` idles the head
//! and tail. A resident whose design has no file on disk, or who has no
//! design, keeps the block figure from `figure.rs`.
pub(crate) mod dragon;
pub(crate) mod net_stitch;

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
            "human" => -0.121,
            "wolf" => -0.233,
            "fox" => -0.19,
            "lynx" => -0.157,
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
const ICON_HEIGHT: f32 = 3.05;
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
    let key = match (platform, kind) {
        (Some(p), _) if p.contains("Sunbeam") => "tanny",
        (Some(p), _) if p.contains("amphibious") => "spindle",
        (Some("doglike interceptor"), _) => "jetty",
        (Some("relay crawler"), _) => "mica",
        (Some(_), _) => return None,
        (None, FigureKind::Human) => "human",
        (None, FigureKind::Wolf) => "wolf",
        (None, FigureKind::Fox) => "fox",
        (None, FigureKind::Lynx) => "lynx",
        (None, FigureKind::Bear) => "bear",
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
    let pieces: Vec<(&Piece, Vec<(Handle<Mesh>, Handle<StandardMaterial>)>)> = design
        .parts
        .iter()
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
                                .with_children(|limb| meshes(limb, Vec3::Y * LIMB_REACH));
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
                        arm.with_children(|arm| meshes(arm, Vec3::ZERO));
                        if side > 0. {
                            right_arm = arm.id();
                        } else {
                            left_arm = Some(arm.id());
                        }
                    }
                }
            }
        })
        .id();
    if stitch {
        net_stitch::spawn(commands, server, root, id, dress);
    }
    (root, right_arm, left_arm)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every design has the parts the animation hangs on, feet on the
    /// ground plane and legs that pivot at a hip above the knee.
    #[test]
    fn cast_designs() {
        assert!(DESIGNS.len() >= 5);
        for d in DESIGNS {
            let count = |want: fn(&Role) -> bool| d.parts.iter().filter(|p| want(&p.role)).count();
            assert_eq!(count(|r| *r == Role::Body), 1, "{}", d.key);
            assert_eq!(count(|r| *r == Role::Head), 1, "{}", d.key);
            let relay = d.key == "mica";
            assert_eq!(
                count(|r| matches!(r, Role::Leg(_))),
                if relay { 4 } else { 2 },
                "{}",
                d.key
            );
            assert_eq!(
                count(|r| matches!(r, Role::Arm(_))),
                if relay { 1 } else { 2 },
                "{}",
                d.key
            );
            for p in d.parts {
                assert!(!p.paint.is_empty(), "{}", d.key);
                match p.role {
                    Role::Leg(s) | Role::Arm(s) => {
                        assert_eq!(p.pivot[0].signum(), s, "{}", d.key);
                        assert!(p.pivot[1] > 0.4 && p.pivot[1] < d.top, "{}", d.key);
                    }
                    Role::Head => assert!(p.pivot[1] > d.top * 0.6, "{}", d.key),
                    _ => {}
                }
            }
            assert!(
                if relay {
                    d.hand[2] > 0.4
                } else {
                    d.hand[1] < -0.3
                },
                "{}",
                d.key
            );
            // The file ships with the preview.
            let file = format!("{}/assets/{}", env!("CARGO_MANIFEST_DIR"), path(d.key));
            assert!(std::path::Path::new(&file).is_file(), "{file}");
        }
    }

    /// The table agrees with the files: each part's mesh has one primitive
    /// per paint entry, in material order, and its node sits at the pivot.
    /// A mismatch would load as a missing or wrongly coloured part.
    #[test]
    fn cast_files_match_table() {
        for d in DESIGNS {
            let file = format!("{}/assets/{}", env!("CARGO_MANIFEST_DIR"), path(d.key));
            let data = std::fs::read(&file).unwrap();
            let len = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
            let doc: serde_json::Value = serde_json::from_slice(&data[20..20 + len]).unwrap();
            let nodes = doc["nodes"].as_array().unwrap();
            assert_eq!(nodes.len(), d.parts.len(), "{}", d.key);
            for p in d.parts {
                let node = nodes
                    .iter()
                    .find(|n| n["mesh"].as_u64() == Some(p.mesh as u64))
                    .unwrap_or_else(|| panic!("{}: no node for mesh {}", d.key, p.mesh));
                let at: Vec<f32> = node["translation"].as_array().map_or(vec![0.; 3], |t| {
                    t.iter().map(|v| v.as_f64().unwrap() as f32).collect()
                });
                for k in 0..3 {
                    assert!((at[k] - p.pivot[k]).abs() < 0.002, "{} {:?}", d.key, p.role);
                }
                let prims = doc["meshes"][p.mesh]["primitives"].as_array().unwrap();
                assert_eq!(prims.len(), p.paint.len(), "{} {:?}", d.key, p.role);
                for (prim, paint) in prims.iter().zip(p.paint) {
                    assert!(prim["attributes"]["NORMAL"].is_u64(), "{}", d.key);
                    let material = prim["material"].as_u64().unwrap() as usize;
                    let name = doc["materials"][material]["name"].as_str().unwrap();
                    let name = name.rsplit('/').next().unwrap().to_lowercase();
                    let want = match paint {
                        Paint::Slot(s) => format!("slot:{s:?}").to_lowercase(),
                        Paint::Hex(c) => format!("hex:{c:06x}"),
                    };
                    assert!(name.starts_with(&want), "{}: {name} is not {want}", d.key);
                }
            }
        }
    }

    /// Who wears what: beast-folk by body kind at their modelled size, and
    /// the three large named Icons at the same ten-foot display scale.
    #[test]
    fn cast_residents() {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let content = &sim.state().data;
        let mut worn = std::collections::BTreeMap::new();
        for p in &content.people {
            let kind = crate::figure::resident_kind(content, p);
            match design_for(p, kind) {
                Some((d, scale)) => {
                    *worn.entry(d.key).or_insert(0) += 1;
                    let tall = d.top * scale;
                    if p.machine.is_some() {
                        let range = if d.key == "mica" {
                            4.3..=4.7
                        } else {
                            3.0..=3.1
                        };
                        assert!(range.contains(&tall), "{}: {tall}", p.name);
                    } else {
                        assert!((1.7..=2.3).contains(&tall), "{}: {tall}", p.name);
                    }
                }
                None => assert!(
                    p.machine.is_some() || matches!(kind, FigureKind::Machine | FigureKind::Beast),
                    "{}",
                    p.name
                ),
            }
        }
        assert_eq!(worn.get("tanny"), Some(&1));
        assert_eq!(worn.get("spindle"), Some(&1));
        assert_eq!(worn.get("jetty"), Some(&1));
        assert_eq!(worn.get("mica"), Some(&1));
        assert!(worn.contains_key("dragon"));
        assert!(worn.contains_key("dragon-swept"));
        let encoded = serde_json::to_vec(&sim.save_view()).unwrap();
        let (state, agents) = serde_json::from_slice(&encoded).unwrap();
        let restored = sim_core::Sim::restore(state, agents).unwrap();
        for (name, key) in [("Gus Roy", "dragon"), ("Kai Oka", "dragon-swept")] {
            for data in [content, &restored.state().data] {
                let person = data.people.iter().find(|p| p.name == name).unwrap();
                let body = &data.bodies[person.body];
                assert_eq!(body.key, "engineered-dragon");
                assert_eq!(body.tail, "thick");
                assert_eq!(body.stance, "digitigrade");
                assert!(person.machine.is_none());
                let (design, scale) =
                    design_for(person, crate::figure::resident_kind(data, person)).unwrap();
                assert_eq!(design.key, key);
                let asset = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("assets")
                    .join(path(design.key));
                assert!(asset.is_file(), "{}", design.key);
                assert!((2.2..=2.3).contains(&(design.top * scale)));
            }
        }
        for key in ["bear", "otter", "seal"] {
            assert!(worn.contains_key(key), "{key}: {worn:?}");
        }
        assert!(worn.get("human").copied().unwrap_or(0) > 0);
        for key in ["wolf", "fox", "lynx"] {
            assert!(worn.get(key).copied().unwrap_or(0) >= 10, "{key}: {worn:?}");
        }
    }

    #[test]
    fn cast_human_keeps_boots_on_the_ground_and_uses_resident_colors() {
        let h = DESIGNS.iter().find(|d| d.key == "human").unwrap();
        assert!((1.76..1.86).contains(&h.top));
        let head = h.parts.iter().find(|p| p.role == Role::Head).unwrap();
        assert!(head.paint.contains(&Paint::Slot(Slot::Body)));
        let data = include_bytes!("../assets/models/tango/cast/human.glb");
        let len = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
        let doc: serde_json::Value = serde_json::from_slice(&data[20..20 + len]).unwrap();
        for leg in h.parts.iter().filter(|p| matches!(p.role, Role::Leg(_))) {
            assert!(leg.paint.contains(&Paint::Slot(Slot::Cloth)));
            let boot = leg
                .paint
                .iter()
                .position(|p| *p == Paint::Hex(0x303441))
                .unwrap();
            let mesh = &doc["meshes"][leg.mesh]["primitives"][boot];
            let i = mesh["attributes"]["POSITION"].as_u64().unwrap() as usize;
            let bounds = &doc["accessors"][i];
            assert!((bounds["min"][1].as_f64().unwrap() + leg.pivot[1] as f64).abs() < 0.002);
            let heel = bounds["min"][2].as_f64().unwrap();
            let toe = bounds["max"][2].as_f64().unwrap();
            assert!(heel < -0.06 && toe > 0.17);
        }
    }

    #[test]
    fn cast_mica_has_a_four_legged_chassis_one_gripper_and_a_dish() {
        let d = DESIGNS.iter().find(|d| d.key == "mica").unwrap();
        for side in [-1., 1.] {
            for z in [-1., 1.] {
                assert!(
                    d.parts
                        .iter()
                        .any(|p| { p.role == Role::Leg(side) && p.pivot[2].signum() == z })
                );
            }
        }
        assert_eq!(
            d.parts
                .iter()
                .filter(|p| matches!(p.role, Role::Arm(_)))
                .count(),
            1
        );
        assert!(d.parts.iter().any(|p| p.role == Role::Head
            && p.pivot[2] < -0.3
            && p.paint.contains(&Paint::Hex(0x52cabc))));
        assert!(d.triangles < 3400);
    }

    #[test]
    fn cast_spindle_keeps_dragon_anatomy_but_has_its_own_armor() {
        let named = |name| DESIGNS.iter().find(|d| d.key == name).unwrap();
        let dragon = named("dragon");
        let mech = named("spindle");
        assert!((1.9..2.3).contains(&mech.top));
        assert_eq!(mech.hand[0], 0.0);
        assert_ne!(dragon.hand, mech.hand);
        assert_eq!(dragon.parts.len(), mech.parts.len());
        assert!(mech.triangles > dragon.triangles && mech.triangles < 3800);
        for (a, b) in dragon.parts.iter().zip(mech.parts) {
            assert_eq!(a.role, b.role);
            assert_eq!(a.pivot, b.pivot);
        }
        assert_ne!(dragon.parts[0].paint, mech.parts[0].paint);
        // Both hands have jaw shells and rubber grips; the head uses
        // instrument glass rather than pupils or the organic eye palette.
        for p in mech.parts.iter().filter(|p| matches!(p.role, Role::Arm(_))) {
            assert!(p.paint.contains(&Paint::Hex(0xc2bba1)));
            assert!(p.paint.contains(&Paint::Hex(0x23282b)));
        }
        let head = mech.parts.iter().find(|p| p.role == Role::Head).unwrap();
        assert!(head.paint.contains(&Paint::Hex(0x8ee8ce)));
        assert!(!head.paint.contains(&Paint::Hex(0x73c9ba)));
    }

    #[test]
    fn cast_jetty_has_folded_wings_and_dorsal_jets() {
        let d = DESIGNS.iter().find(|d| d.key == "jetty").unwrap();
        let body = d.parts.iter().find(|p| p.role == Role::Body).unwrap();
        let head = d.parts.iter().find(|p| p.role == Role::Head).unwrap();
        assert!(body.paint.contains(&Paint::Hex(0xedece4)));
        assert!(body.paint.contains(&Paint::Hex(0xd25329)));
        assert!(head.paint.contains(&Paint::Hex(0x8de3ef)));
        let tail = d.parts.iter().find(|p| p.role == Role::Tail).unwrap();
        assert!(tail.paint.contains(&Paint::Hex(0x848f94)));
        for part in d.parts.iter().filter(|p| matches!(p.role, Role::Leg(_))) {
            assert!(part.paint.contains(&Paint::Hex(0xd25329)));
        }
        assert!((2.3..2.6).contains(&d.top));
        assert!((-0.78..-0.70).contains(&d.hand[1]));
        assert!(d.triangles < 4500);

        let data = include_bytes!("../assets/models/tango/cast/jetty.glb");
        let len = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
        let doc: serde_json::Value = serde_json::from_slice(&data[20..20 + len]).unwrap();
        let mut wing_span = [0.0_f64; 2];
        for p in doc["meshes"][body.mesh]["primitives"].as_array().unwrap() {
            let acc = p["attributes"]["POSITION"].as_u64().unwrap() as usize;
            let a = &doc["accessors"][acc];
            wing_span[0] = wing_span[0].min(a["min"][0].as_f64().unwrap());
            wing_span[1] = wing_span[1].max(a["max"][0].as_f64().unwrap());
        }
        assert!((-0.83..-0.58).contains(&wing_span[0]));
        assert!((0.58..0.83).contains(&wing_span[1]));
        assert!((wing_span[0] + wing_span[1]).abs() < 0.01);
    }

    #[test]
    fn cast_tanny_has_a_wide_robe_and_an_eyeless_mask() {
        let d = DESIGNS.iter().find(|d| d.key == "tanny").unwrap();
        let body = d.parts.iter().find(|p| p.role == Role::Body).unwrap();
        let head = d.parts.iter().find(|p| p.role == Role::Head).unwrap();
        let visor = head
            .paint
            .iter()
            .position(|p| *p == Paint::Hex(0x20565b))
            .unwrap();
        assert!(!head.paint.contains(&Paint::Hex(0xe07161)));
        assert!(body.paint.contains(&Paint::Hex(0xe07161)));
        let robe = body
            .paint
            .iter()
            .position(|p| *p == Paint::Hex(0x314745))
            .unwrap();
        let data = include_bytes!("../assets/models/tango/cast/tanny.glb");
        let len = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
        let doc: serde_json::Value = serde_json::from_slice(&data[20..20 + len]).unwrap();
        let visor_mat = doc["meshes"][head.mesh]["primitives"][visor]["material"]
            .as_u64()
            .unwrap() as usize;
        let material = &doc["materials"][visor_mat];
        assert_eq!(material["alphaMode"].as_str().unwrap_or("OPAQUE"), "OPAQUE");
        let tint = &material["pbrMetallicRoughness"]["baseColorFactor"];
        assert_eq!(tint[3].as_f64().unwrap_or(1.0), 1.0);
        let index = doc["meshes"][body.mesh]["primitives"][robe]["attributes"]["POSITION"]
            .as_u64()
            .unwrap() as usize;
        let bounds = &doc["accessors"][index];
        assert!(bounds["max"][0].as_f64().unwrap() > 0.60);
        assert!(bounds["min"][0].as_f64().unwrap() < -0.60);
        assert!(bounds["min"][1].as_f64().unwrap() < 0.56);
        assert!(d.triangles < 5600);
    }

    #[test]
    fn cast_icons_keep_world_size_at_every_zoom() {
        for base in [1.0, 3.72, 4.0, 4.32] {
            for span in [18.0, 89.0, 90.0, 91.0, 720.0, 6000.0] {
                assert_eq!(ground_scale(base, span, true, false), base);
                assert_eq!(ground_scale(base, span, false, true), base);
                assert_eq!(ground_scale(base, span, true, true), base);
            }
        }
        assert!(ground_scale(1.0, 720.0, false, false) > 1.0);
        assert_eq!(ground_scale(1.0, 6000.0, false, false), 7.0);
    }

    /// The identity colour stays on cloth: no beast design paints head,
    /// tail or bare limbs with the coat slot.
    #[test]
    fn cast_coat_is_cloth() {
        for d in DESIGNS
            .iter()
            .filter(|d| matches!(d.key, "wolf" | "fox" | "lynx" | "dragon" | "dragon-swept"))
        {
            for p in d.parts {
                if matches!(p.role, Role::Head | Role::Tail | Role::Leg(_)) {
                    assert!(!p.paint.contains(&Paint::Slot(Slot::Coat)), "{}", d.key);
                }
            }
            assert!(
                d.parts
                    .iter()
                    .any(|p| p.paint.contains(&Paint::Slot(Slot::Coat)))
            );
        }
    }
}
