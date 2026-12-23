//! Present the boat shed's existing work without advancing the voyage.
use super::Skiff;
use crate::{bridge::Feed, figure::FigureKind, scene::Figure};
use bevy::{
    camera::visibility::NoFrustumCulling, gltf::GltfAssetLabel, prelude::*,
    scene::SceneInstanceReady,
};
use sim_core::{Payload, VoyageStage};

const MODEL: &str = "models/tango/cast/kittiwake-skiff-work.glb";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Load = 0,
    Haul = 1,
    Unload = 2,
}

fn action(feed: &Feed, boat: u32) -> Option<(usize, Action, u64)> {
    let frame = &feed.view;
    let bay = super::is_bay_fishing_boat(feed, boat);
    if let Some(voyage) = frame.vessel_voyage(boat) {
        if !bay && feed.data.rooms[voyage.water].key != "sea-kittiwake-outer-water" {
            return None;
        }
        let pose = &frame.poses[voyage.crew];
        let action = match voyage.stage {
            VoyageStage::Working => Action::Haul,
            VoyageStage::Outbound if !bay && frame.minute.saturating_sub(pose.start) < 2 => {
                let checkout = frame.events.iter().find(|event| {
                    event.actor == voyage.crew
                        && event.system == "tool-checkout"
                        && event.time <= pose.start
                        && matches!(event.payload, Payload::ToolCheckout { field, resource, .. }
                            if field == voyage.water && feed.data.resources[resource].key == "kitt-groundfish")
                })?;
                if checkout.kind != "checkout" {
                    return None;
                }
                Action::Load
            }
            _ => return None,
        };
        return Some((voyage.crew, action, pose.start));
    }
    frame.events.iter().find_map(|event| {
        (frame.minute.saturating_sub(event.time) < 2
            && event.kind == "landed catch"
            && event.system == "resources"
            && feed.data.rooms[event.room].key == if bay { "bay-ferry" } else { "kitt-landing" }
            && matches!(event.payload, Payload::Harvest { boat: Some(serial), kg, resource: Some(resource), .. }
                if serial == boat && kg > 0 && (bay || feed.data.resources[resource].key == "kitt-groundfish")))
        .then_some((event.actor, Action::Unload, event.time))
    })
}

struct Station {
    player: Entity,
    net: Option<Entity>,
    basket: Option<Entity>,
}

#[derive(Component)]
pub(crate) struct CrewRig {
    stations: [Option<Station>; 3],
    clips: Option<[AnimationNodeIndex; 3]>,
    playing: Option<(usize, Action, u64)>,
}

fn spawn(commands: &mut Commands, server: &AssetServer, hull: Entity) {
    let clips: [Handle<AnimationClip>; 3] =
        [0, 1, 2].map(|index| server.load(GltfAssetLabel::Animation(index).from_asset(MODEL)));
    let root = commands
        .spawn((
            CrewRig {
                stations: [None, None, None],
                clips: None,
                playing: None,
            },
            SceneRoot(server.load(GltfAssetLabel::Scene(0).from_asset(MODEL))),
            Visibility::Hidden,
            Transform::IDENTITY,
        ))
        .observe(
            move |ready: On<SceneInstanceReady>,
                  mut commands: Commands,
                  children: Query<&Children>,
                  nodes: Query<(&Name, Has<AnimationPlayer>, Has<Mesh3d>)>,
                  mut graphs: ResMut<Assets<AnimationGraph>>,
                  mut rigs: Query<&mut CrewRig>| {
                let Ok(mut rig) = rigs.get_mut(ready.entity) else {
                    return;
                };
                let (graph, indices) = AnimationGraph::from_clips(clips.clone());
                let graph = AnimationGraphHandle(graphs.add(graph));
                rig.clips = Some([indices[0], indices[1], indices[2]]);
                for entity in children.iter_descendants(ready.entity) {
                    let Ok((name, true, _)) = nodes.get(entity) else {
                        continue;
                    };
                    let index = match name.as_str() {
                        "crew-human" => 0,
                        "crew-lynx" => 1,
                        "crew-fox" => 2,
                        _ => continue,
                    };
                    commands
                        .entity(entity)
                        .insert((graph.clone(), Visibility::Hidden));
                    let mut station = Station {
                        player: entity,
                        net: None,
                        basket: None,
                    };
                    for child in children.iter_descendants(entity) {
                        if let Ok((name, _, mesh)) = nodes.get(child) {
                            if name.ends_with("-net") {
                                station.net = Some(child);
                            }
                            if name.ends_with("-basket") {
                                station.basket = Some(child);
                            }
                            if mesh {
                                commands.entity(child).insert(NoFrustumCulling);
                            }
                        }
                    }
                    rig.stations[index] = Some(station);
                }
            },
        )
        .id();
    // Attach now so a hull removed by the next update also removes its rig.
    commands.entity(hull).add_child(root);
}

pub(crate) fn update(
    mut commands: Commands,
    feed: Res<Feed>,
    server: Res<AssetServer>,
    hulls: Query<(Entity, &Skiff, &Children)>,
    mut rigs: Query<(&mut CrewRig, &mut Transform)>,
    mut players: Query<&mut AnimationPlayer>,
    figures: Query<(Entity, &Figure)>,
    mut visibility: Query<&mut Visibility>,
) {
    for (hull, skiff, children) in &hulls {
        let work = action(&feed, skiff.0).and_then(|(crew, action, start)| {
            let index = match crate::figure::resident_kind(&feed.data, &feed.data.people[crew]) {
                FigureKind::Human => 0,
                FigureKind::Lynx => 1,
                FigureKind::Fox => 2,
                _ => return None,
            };
            Some((crew, action, start, index))
        });
        let Some(root) = children.iter().find(|&child| rigs.contains(child)) else {
            let moored_at_kittiwake = feed.view.vessels.iter().any(|vessel| {
                vessel.serial == skiff.0
                    && matches!(vessel.place, sim_core::Place::Room(room)
                        if feed.data.rooms[room].key == "kitt-landing")
            });
            if work.is_some() || moored_at_kittiwake || super::is_bay_fishing_boat(&feed, skiff.0) {
                spawn(&mut commands, &server, hull);
            }
            continue;
        };
        let Ok((mut rig, mut transform)) = rigs.get_mut(root) else {
            continue;
        };
        let Ok(mut vis) = visibility.get_mut(root) else {
            continue;
        };
        *vis = Visibility::Hidden;
        let Some((crew, action, start, index)) = work else {
            rig.playing = None;
            continue;
        };
        let Some(clips) = rig.clips else { continue };
        let Some(station) = &rig.stations[index] else {
            continue;
        };
        let Ok(mut player) = players.get_mut(station.player) else {
            continue;
        };
        *vis = Visibility::Inherited;
        let key = (crew, action, start);
        if rig.playing != Some(key) {
            player.stop_all();
            let clip = player.start(clips[action as usize]);
            if action == Action::Haul {
                clip.repeat();
            }
        }
        for (i, station) in rig.stations.iter().enumerate() {
            let Some(station) = station else { continue };
            for (entity, show) in [
                (Some(station.player), i == index),
                (station.net, action != Action::Unload),
                (station.basket, action == Action::Unload),
            ] {
                if let Some(entity) = entity
                    && let Ok(mut vis) = visibility.get_mut(entity)
                {
                    *vis = super::hull_part(show);
                }
            }
        }
        // The authored shore station faces the transom. Offshore, move that
        // same work pose forward onto the stern sheets with the net.
        let stern = [-2.80, -2.82, -2.92][index];
        transform.translation = Vec3::new(
            0.,
            if action == Action::Haul { 0.30 } else { 0. },
            if action == Action::Haul { -1.05 } else { stern },
        );
        if super::is_bay_fishing_boat(&feed, skiff.0) {
            // The outboard occupies the transom. Work from the open sole
            // and face the pier when lifting the landed basket.
            transform.translation = Vec3::new(0., super::FISHING_SOLE, 0.);
            transform.rotation = if action == Action::Unload {
                Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)
            } else {
                Quat::IDENTITY
            };
        }
        rig.playing = Some(key);
        if let Some((entity, _)) = figures.iter().find(|(_, figure)| figure.0 == crew)
            && let Ok(mut vis) = visibility.get_mut(entity)
        {
            *vis = Visibility::Hidden;
        }
    }
}
