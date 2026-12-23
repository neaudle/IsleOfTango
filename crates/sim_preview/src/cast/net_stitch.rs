//! Swap in the fitted, skinned human only while the sim has a net under repair.
use bevy::camera::visibility::NoFrustumCulling;
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use bevy::scene::SceneInstanceReady;

use super::Dress;
use crate::{Feed, workbenches};

const FILE: &str = "models/tango/cast/needle_cove_net_stitch.glb";

#[derive(Component)]
pub(crate) struct RigidMesh(pub usize);

#[derive(Component)]
pub(crate) struct StitchRig {
    resident: usize,
    figure: Entity,
    player: Option<(Entity, AnimationNodeIndex)>,
}

pub(super) fn spawn(
    commands: &mut Commands,
    server: &AssetServer,
    figure: Entity,
    resident: usize,
    dress: &Dress,
) {
    let clip = server.load(GltfAssetLabel::Animation(0).from_asset(FILE));
    let wardrobe = [
        dress.body.clone(),
        dress.cloth.clone(),
        dress.coat.clone(),
        dress.ink.clone(),
    ]
    .into_iter()
    .enumerate()
    .map(|(primitive, material)| {
        let mesh: Handle<Mesh> =
            server.load(GltfAssetLabel::Primitive { mesh: 0, primitive }.from_asset(FILE));
        (mesh, material)
    })
    .collect::<Vec<_>>();

    commands
        .spawn((
            StitchRig {
                resident,
                figure,
                player: None,
            },
            SceneRoot(server.load(GltfAssetLabel::Scene(0).from_asset(FILE))),
            Visibility::Hidden,
            ChildOf(figure),
        ))
        .observe(
            move |ready: On<SceneInstanceReady>,
                  mut commands: Commands,
                  children: Query<&Children>,
                  meshes: Query<&Mesh3d>,
                  players: Query<(), With<AnimationPlayer>>,
                  mut rigs: Query<&mut StitchRig>,
                  mut graphs: ResMut<Assets<AnimationGraph>>| {
                let Ok(mut rig) = rigs.get_mut(ready.entity) else {
                    return;
                };
                for entity in children.iter_descendants(ready.entity) {
                    if players.contains(entity) {
                        let (graph, node) = AnimationGraph::from_clip(clip.clone());
                        commands
                            .entity(entity)
                            .insert(AnimationGraphHandle(graphs.add(graph)));
                        rig.player = Some((entity, node));
                    }
                    if let Ok(mesh) = meshes.get(entity) {
                        commands.entity(entity).insert(NoFrustumCulling);
                        if let Some((_, material)) =
                            wardrobe.iter().find(|(handle, _)| *handle == mesh.0)
                        {
                            commands
                                .entity(entity)
                                .insert(MeshMaterial3d(material.clone()));
                        }
                    }
                }
            },
        );
}

pub(crate) fn show(
    feed: Res<Feed>,
    figures: Query<&Transform, With<crate::scene::Figure>>,
    mut rigs: Query<(&StitchRig, &mut Transform, &mut Visibility), Without<crate::scene::Figure>>,
    mut rigid: Query<(&RigidMesh, &mut Visibility), Without<StitchRig>>,
    mut players: Query<&mut AnimationPlayer>,
) {
    for (rig, mut transform, mut visibility) in &mut rigs {
        let Ok(figure) = figures.get(rig.figure) else {
            continue;
        };
        let active = workbenches::stitching(&feed.data, &feed.view.poses[rig.resident]);
        let mut showing = false;
        if let Some((entity, node)) = rig.player
            && let Ok(mut player) = players.get_mut(entity)
        {
            if active {
                player
                    .play(node)
                    .repeat()
                    .pause()
                    .set_seek_time((feed.view.visual_time() % 2.4) as f32);
                showing = true;
            } else {
                player.stop_all();
            }
        }
        // The fitted reach stays in metres when overview enlarges the cast.
        transform.scale = figure.scale.recip();
        visibility.set_if_neq(if showing {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        for (mesh, mut visibility) in &mut rigid {
            if mesh.0 == rig.resident {
                visibility.set_if_neq(if showing {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                });
            }
        }
    }
}
