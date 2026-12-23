//! Crosswind's deck fittings and the crew's catch transfer at the moored hull.
use crate::{bridge::Feed, figure::FigureKind, ports::Pier, scene::Figure};
use bevy::{
    camera::visibility::NoFrustumCulling, gltf::GltfAssetLabel, prelude::*,
    scene::SceneInstanceReady,
};
use sim_core::{Payload, Place, geography::ground::CROSSWIND_BERTH_X};

pub(crate) const DECK_HALF: f32 = 2.9;
const HANDOFF: &str = "models/tango/cast/crosswind-catch-handoff.glb";
const HANDOFF_MINUTES: f64 = 3.;
const CLIP_SECONDS: f32 = 124. / 30.;

pub(super) fn cleat_offset() -> f32 {
    -CROSSWIND_BERTH_X as f32 - DECK_HALF + 0.32
}

#[derive(Component)]
pub(crate) struct Handoff {
    vessel: u32,
    rigs: Vec<(Entity, String, AnimationNodeIndex)>,
}

pub(crate) fn build(commands: &mut Commands, server: &AssetServer, feed: &Feed, pier: Pier) {
    let fittings: Handle<Scene> =
        server.load("models/tango/harbor/crosswind-berth-fittings.glb#Scene0");
    let handoff: Handle<Scene> = server.load(GltfAssetLabel::Scene(0).from_asset(HANDOFF));
    let clip: Handle<AnimationClip> = server.load(GltfAssetLabel::Animation(0).from_asset(HANDOFF));

    for (serial, _) in feed.data.things.iter().enumerate().filter(|(_, thing)| {
        thing.at == pier.room && feed.data.thing_kinds[thing.kind].key == "work-skiff"
    }) {
        let vessel = serial as u32;
        let Some(slot) = super::work_berth(feed, pier.room, vessel) else {
            continue;
        };
        let edge = Vec3::new(pier.shore.x - DECK_HALF, crate::scene::deck_top(), slot.z);
        commands.spawn((
            SceneRoot(fittings.clone()),
            Transform::from_translation(edge),
        ));
        // The authored station faces the skiff, 40 cm inboard and 72 cm
        // along the deck from the ladder. Keep it in the pier frame.
        let clip = clip.clone();
        commands
            .spawn((
                Handoff {
                    vessel,
                    rigs: Vec::new(),
                },
                SceneRoot(handoff.clone()),
                Transform::from_translation(edge + Vec3::new(0.40, 0., 0.72))
                    .with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)),
                Visibility::Hidden,
            ))
            .observe(
                move |ready: On<SceneInstanceReady>,
                      mut commands: Commands,
                      children: Query<&Children>,
                      names: Query<&Name>,
                      players: Query<(), With<AnimationPlayer>>,
                      meshes: Query<(), With<Mesh3d>>,
                      mut graphs: ResMut<Assets<AnimationGraph>>,
                      mut handoffs: Query<&mut Handoff>| {
                    let Ok(mut handoff) = handoffs.get_mut(ready.entity) else {
                        return;
                    };
                    let (graph, node) = AnimationGraph::from_clip(clip.clone());
                    let graph = AnimationGraphHandle(graphs.add(graph));
                    for entity in children.iter_descendants(ready.entity) {
                        if meshes.contains(entity) {
                            commands.entity(entity).insert(NoFrustumCulling);
                        }
                        if let Ok(name) = names.get(entity)
                            && name.starts_with("handoff-")
                        {
                            commands.entity(entity).insert(Visibility::Hidden);
                            if players.contains(entity) {
                                commands.entity(entity).insert(graph.clone());
                                handoff.rigs.push((entity, name.to_string(), node));
                            }
                        }
                    }
                },
            );
    }
}

pub(crate) fn delivery(feed: &Feed, room: usize, vessel: u32) -> Option<(usize, f32)> {
    if feed.fleet.piers.crosswind?.room != room
        || super::work_berth(feed, room, vessel).is_none()
        || feed.view.vessel_voyage(vessel).is_some()
        || !feed
            .view
            .vessels
            .iter()
            .any(|boat| boat.serial == vessel && boat.place == Place::Room(room))
    {
        return None;
    }
    feed.view.events.iter().find_map(|event| {
        let elapsed = feed.view.visual_time() - event.time as f64;
        (event.room == room
            && event.system == "resources"
            && event.kind == "landed catch"
            && (0. ..HANDOFF_MINUTES).contains(&elapsed)
            && matches!(event.payload, Payload::Harvest { boat: Some(serial), kg, resource: Some(resource), .. }
                if serial == vessel && kg > 0 && feed.data.resources[resource].field
                    .is_some_and(|field| feed.data.rooms[field].key == "sea-south-shoals")))
        .then_some((
            event.actor,
            (elapsed / HANDOFF_MINUTES) as f32 * CLIP_SECONDS,
        ))
    })
}

fn species_rig(feed: &Feed, crew: usize) -> Option<&'static str> {
    Some(
        match crate::figure::resident_kind(&feed.data, &feed.data.people[crew]) {
            FigureKind::Human => "handoff-human",
            FigureKind::Bear => "handoff-bear",
            FigureKind::Fox => "handoff-fox",
            FigureKind::Lynx => "handoff-lynx",
            FigureKind::Otter => "handoff-otter",
            FigureKind::Seal => "handoff-seal",
            FigureKind::Wolf => "handoff-wolf",
            _ => return None,
        },
    )
}

pub(crate) fn update(
    feed: Res<Feed>,
    handoffs: Query<(Entity, &Handoff)>,
    mut players: Query<&mut AnimationPlayer>,
    figures: Query<(Entity, &Figure)>,
    mut visibility: Query<&mut Visibility>,
) {
    for (root, handoff) in &handoffs {
        let work = feed
            .fleet
            .piers
            .crosswind
            .and_then(|pier| delivery(&feed, pier.room, handoff.vessel))
            .and_then(|(crew, seconds)| Some((crew, seconds, species_rig(&feed, crew)?)));
        let mut active = None;
        for (entity, name, node) in &handoff.rigs {
            let showing = work.is_some_and(|(_, _, rig)| name == rig);
            if let Ok(mut vis) = visibility.get_mut(*entity) {
                *vis = super::hull_part(showing);
            }
            if let Some((crew, seconds, _)) = work.filter(|_| showing)
                && let Ok(mut player) = players.get_mut(*entity)
            {
                player.play(*node).pause().set_seek_time(seconds);
                active = Some(crew);
            }
        }
        if let Ok(mut vis) = visibility.get_mut(root) {
            *vis = super::hull_part(active.is_some());
        }
        if let Some(crew) = active
            && let Some((entity, _)) = figures.iter().find(|(_, figure)| figure.0 == crew)
            && let Ok(mut vis) = visibility.get_mut(entity)
        {
            *vis = Visibility::Hidden;
        }
    }
}
