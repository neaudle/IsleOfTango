//! Shared motion and attachment sockets for both organic dragon bodies.
use super::{Design, Dress, Paint, Role, path};
use crate::figure::Slot;
use crate::scene::{Base, Figure};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use bevy::scene::SceneInstanceReady;
use std::f32::consts::{FRAC_PI_2, TAU};

pub(super) fn rigged_key(key: &str) -> Option<&'static str> {
    match key {
        "dragon" => Some("dragon-rigged"),
        "dragon-swept" => Some("dragon-swept-rigged"),
        _ => None,
    }
}

#[derive(Component, Default)]
pub(crate) struct Rig {
    player: Option<(Entity, [AnimationNodeIndex; 3])>,
    yaw: Option<f32>,
    turn_phase: f32,
    sit: f32,
}

impl Rig {
    pub(crate) fn pose(
        &mut self,
        players: &mut Query<&mut AnimationPlayer>,
        yaw: f32,
        stride: Option<f32>,
        seat: Option<f32>,
        dt: f32,
    ) -> f32 {
        // Sit starts standing, so its first frame is also the neutral pose.
        let seat = seat.unwrap_or(0.);
        self.sit += (seat - self.sit).clamp(-dt / 0.8, dt / 0.8);
        let previous = self.yaw.unwrap_or(yaw);
        let difference = (yaw - previous).sin().atan2((yaw - previous).cos());
        let (clip, time, yaw) = if let Some(phase) = stride {
            (0, phase * (32. / 30.), yaw)
        } else if seat > 0. || self.sit > 0. {
            (2, self.sit * 0.8, yaw)
        } else if difference.abs() > 0.04 {
            // The clip counters 90 degrees of root yaw per cycle. Reverse
            // playback for a rightward pivot to keep the planted foot in phase.
            let step = difference.clamp(-FRAC_PI_2 * dt, FRAC_PI_2 * dt);
            self.turn_phase = (self.turn_phase - step / FRAC_PI_2).rem_euclid(1.);
            (1, self.turn_phase * (32. / 30.), previous + step)
        } else {
            (2, 0., yaw)
        };
        self.yaw = Some(yaw.rem_euclid(TAU));
        if let Some((entity, clips)) = self.player
            && let Ok(mut player) = players.get_mut(entity)
        {
            let node = clips[clip];
            if !player.is_playing_animation(node) {
                player.stop_all();
            }
            player.play(node).pause().set_seek_time(time);
        }
        yaw
    }
}

pub(super) fn spawn(
    commands: &mut Commands,
    server: &AssetServer,
    base: &Handle<Mesh>,
    id: usize,
    design: &'static Design,
    scale: f32,
    dress: &Dress,
    key: &str,
    paint: &mut dyn FnMut(&Paint) -> Handle<StandardMaterial>,
) -> (Entity, Entity, Option<Entity>) {
    let root = commands
        .spawn((
            Figure(id),
            Rig::default(),
            Transform::from_scale(Vec3::splat(scale)),
            Visibility::Inherited,
        ))
        .id();
    commands.entity(root).with_child((
        Base(id),
        Mesh3d(base.clone()),
        MeshMaterial3d(dress.coat.clone()),
        crate::scene::activity_marker_transform(),
        bevy::light::NotShadowCaster,
    ));

    // Keep the same mounting frames for tools and shopping bags. Once the
    // scene is ready these mounts move with their respective hand joints.
    let right = commands
        .spawn((
            Transform::from_translation(design.shoulder().into()),
            Visibility::Inherited,
        ))
        .id();
    let left_shoulder = design
        .parts
        .iter()
        .find(|p| p.role == Role::Arm(-1.))
        .unwrap();
    let left = commands
        .spawn((
            Transform::from_translation(left_shoulder.pivot.into()),
            Visibility::Inherited,
        ))
        .id();
    commands.entity(root).add_children(&[right, left]);

    let file = path(key);
    let colours = [
        Paint::Slot(Slot::Body),
        Paint::Slot(Slot::Cloth),
        Paint::Slot(Slot::Coat),
        Paint::Slot(Slot::Ink),
        Paint::Slot(Slot::Pale),
        Paint::Hex(if key == "dragon-rigged" {
            0x283840
        } else {
            0x423646
        }),
        Paint::Hex(0x73c9ba),
        Paint::Hex(0xa84635),
        Paint::Hex(0xc8643c),
    ];
    let wardrobe: Vec<(Handle<Mesh>, Handle<StandardMaterial>)> = colours
        .iter()
        .enumerate()
        .map(|(primitive, colour)| {
            (
                server.load(
                    GltfAssetLabel::Primitive { mesh: 0, primitive }.from_asset(file.clone()),
                ),
                paint(colour),
            )
        })
        .collect();
    let clips: [Handle<AnimationClip>; 3] =
        [0, 1, 2].map(|i| server.load(GltfAssetLabel::Animation(i).from_asset(file.clone())));
    let hand = Vec3::from_array(design.hand);
    let scene = commands
        .spawn(SceneRoot(
            server.load(GltfAssetLabel::Scene(0).from_asset(file)),
        ))
        .observe(
            move |ready: On<SceneInstanceReady>,
                  mut commands: Commands,
                  children: Query<&Children>,
                  entities: Query<(Option<&Name>, Option<&Mesh3d>, Has<AnimationPlayer>)>,
                  joints: Query<(&Transform, &ChildOf)>,
                  mut graphs: ResMut<Assets<AnimationGraph>>,
                  mut rigs: Query<&mut Rig>| {
                for entity in children.iter_descendants(ready.entity) {
                    let Ok((name, mesh, player)) = entities.get(entity) else {
                        continue;
                    };
                    if player && let Ok(mut rig) = rigs.get_mut(root) {
                        let (graph, nodes) = AnimationGraph::from_clips(clips.clone());
                        commands
                            .entity(entity)
                            .insert(AnimationGraphHandle(graphs.add(graph)));
                        rig.player = Some((entity, [nodes[0], nodes[1], nodes[2]]));
                    }
                    if let Some(mesh) = mesh
                        && let Some((_, material)) =
                            wardrobe.iter().find(|(handle, _)| *handle == mesh.0)
                    {
                        // Animated tail and wing bounds can extend beyond the bind mesh.
                        commands
                            .entity(entity)
                            .insert((MeshMaterial3d(material.clone()), NoFrustumCulling));
                    }
                    let (mount, left_at) = match name.map(Name::as_str) {
                        Some("grip.R") => (right, None),
                        Some("hand.L") => (left, Some(Vec3::from_array(left_shoulder.pivot))),
                        _ => continue,
                    };
                    // SceneReady can run before transform propagation. Build the
                    // bind frame from locals so attachment orientation is stable.
                    let mut bind = Transform::IDENTITY;
                    let mut joint = entity;
                    while joint != ready.entity {
                        let Ok((local, parent)) = joints.get(joint) else {
                            break;
                        };
                        bind = local.mul_transform(bind);
                        joint = parent.parent();
                    }
                    let at = left_at.unwrap_or(bind.translation - hand);
                    let local = GlobalTransform::from_translation(at)
                        .reparented_to(&GlobalTransform::from(bind));
                    commands.entity(entity).add_child(mount);
                    commands.entity(mount).insert(local);
                }
            },
        )
        .id();
    commands.entity(root).add_child(scene);
    (root, right, Some(left))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_dragon_rigs_share_clip_and_socket_contract() {
        for key in ["dragon", "dragon-swept"] {
            let file = path(rigged_key(key).unwrap());
            let bytes =
                std::fs::read(format!("{}/assets/{file}", env!("CARGO_MANIFEST_DIR"))).unwrap();
            let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
            let glb: serde_json::Value = serde_json::from_slice(&bytes[20..20 + length]).unwrap();
            let clips = glb["animations"].as_array().unwrap();
            assert_eq!(clips.len(), 3, "{key}");
            for (clip, name) in clips.iter().zip(["Walk", "Turn", "Sit"]) {
                assert_eq!(clip["name"], name, "{key}");
            }
            let nodes = glb["nodes"].as_array().unwrap();
            let joints = glb["skins"][0]["joints"].as_array().unwrap();
            for socket in ["grip.R", "hand.L"] {
                assert!(
                    joints
                        .iter()
                        .any(|joint| nodes[joint.as_u64().unwrap() as usize]["name"] == socket),
                    "{key} {socket}"
                );
            }
            let primitives = glb["meshes"][0]["primitives"].as_array().unwrap();
            assert_eq!(primitives.len(), 9, "{key}");
            for (primitive, slot) in primitives
                .iter()
                .zip(["body", "cloth", "coat", "ink", "pale"])
            {
                let material = primitive["material"].as_u64().unwrap() as usize;
                assert_eq!(
                    glb["materials"][material]["name"],
                    format!("slot:{slot}"),
                    "{key}"
                );
            }
        }
    }
}
