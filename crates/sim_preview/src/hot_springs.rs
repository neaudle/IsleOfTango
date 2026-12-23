use crate::{
    Feed, figure,
    scene::{Figure, color},
    terrain,
};
use bevy::{
    camera::visibility::NoFrustumCulling,
    gltf::{GltfAssetLabel, GltfMaterialName},
    light::NotShadowCaster,
    prelude::*,
    scene::SceneInstanceReady,
};
use sim_core::thermal::SPRINGS_ROOM;

// Both shipped GLBs put their authored scene after an empty scene.
pub(crate) const SPRINGS_SCENE: usize = 1;
const POOLS: &str = "models/tango/hot_springs/pools.glb";
const CLIPS: &str = "models/tango/hot_springs/soak_clips.glb";
const WATERLINE: f32 = 0.7;
const POOL_OFFSET: f32 = 10.;

fn bank(feed: &Feed, room: usize) -> Vec3 {
    let r = &feed.data.rooms[room];
    Vec3::new(
        r.x as f32,
        terrain::surface(&feed.ground, r.x, r.y) as f32,
        r.y as f32,
    )
}

fn pool(feed: &Feed, room: usize) -> Vec3 {
    let at = bank(feed, room) + Vec3::X * POOL_OFFSET;
    at.with_y(terrain::surface(&feed.ground, at.x.into(), at.z.into()) as f32 + WATERLINE)
}

#[derive(Component)]
pub struct Steam(Vec3, f32);

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
) {
    let Some(room) = feed.data.rooms.iter().position(|r| r.key == SPRINGS_ROOM) else {
        return;
    };
    let centre = pool(&feed, room);
    commands.spawn((
        SceneRoot(server.load(GltfAssetLabel::Scene(SPRINGS_SCENE).from_asset(POOLS))),
        Transform::from_translation(pool_origin(&feed, room)),
    ));
    let rock = meshes.add(Sphere::new(1.).mesh().ico(1).unwrap());
    let mist = materials.add(StandardMaterial {
        base_color: Color::srgba(0.87, 0.94, 0.91, 0.13),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    for i in 0..8 {
        let angle = i as f32 * std::f32::consts::TAU / 8.;
        let at = centre + Vec3::new(angle.cos(), 0., angle.sin()) * 4.;
        commands.spawn((
            Steam(at, i as f32 / 8.),
            Mesh3d(rock.clone()),
            MeshMaterial3d(mist.clone()),
            Transform::from_translation(at),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
}

pub fn steam(
    feed: Res<Feed>,
    time: Res<Time>,
    mut wisps: Query<(&Steam, &mut Transform, &mut Visibility)>,
) {
    for (Steam(at, offset), mut transform, mut visibility) in &mut wisps {
        *visibility = if feed.view.weather.celsius <= 8 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let rise = (time.elapsed_secs() * 0.19 + offset).fract();
        transform.translation = *at + Vec3::new(rise * 2., 0.5 + rise * 3., 0.);
        transform.scale = Vec3::new(1.5 + rise, 0.45 + rise * 0.5, 0.85 + rise);
    }
}

// Keep the first and last stretch between the trail node and the authored
// dry flagstone on the normal walking rig.
const APPROACH: f32 = 0.025;
const TRANSITION: f32 = 0.16;
const FLAGSTONE: Vec3 = Vec3::new(-8.85, 0.07, 0.);
const LEDGE: Vec3 = Vec3::new(-3.45, -0.2, 0.);

fn seat_offset(feed: &Feed, i: usize) -> f32 {
    let action = &feed.view.poses[i];
    let slot = feed
        .view
        .poses
        .iter()
        .enumerate()
        .filter(|&(j, p)| {
            p.room == action.room && p.springs_soak && (p.start, j) < (action.start, i)
        })
        .count();
    (slot as f32 - 1.5) * 0.85
}

fn pool_origin(feed: &Feed, room: usize) -> Vec3 {
    pool(feed, room) - Vec3::Y * WATERLINE
}

pub fn pose(feed: &Feed, i: usize, progress: f32) -> (Vec3, Option<f64>, bool) {
    let room = feed.view.poses[i].room;
    let origin = pool_origin(feed, room);
    let distance = progress.min(1. - progress);
    let flagstone = origin + FLAGSTONE;
    let point = if distance < APPROACH {
        bank(feed, room).lerp(flagstone, distance / APPROACH)
    } else {
        let t = ((distance - APPROACH) / (TRANSITION - APPROACH)).min(1.);
        flagstone.lerp(origin + LEDGE + Vec3::Z * seat_offset(feed, i), t)
    };
    let heading = if progress < 0.5 {
        0.
    } else {
        std::f64::consts::PI
    };
    (point, Some(heading), distance < TRANSITION)
}

#[derive(Component, Default)]
pub struct Soaker {
    resident: usize,
    slot: usize,
    animation: Option<(Entity, [AnimationNodeIndex; 3])>,
}

fn spawn(
    commands: &mut Commands,
    server: &AssetServer,
    feed: &Feed,
    i: usize,
    kind: figure::FigureKind,
    body: &'static str,
    slot: usize,
) {
    let clips: [Handle<AnimationClip>; 3] =
        [0, 1, 2].map(|index| server.load(GltfAssetLabel::Animation(index).from_asset(CLIPS)));
    let person = &feed.data.people[i];
    let tones = figure::model(kind);
    let wardrobe = [
        ("coat", crate::style::COATS[i % crate::style::COATS.len()]),
        ("cloth", figure::CLOTH),
        ("body", tones.body_tone(person.body_tone_source())),
        ("pale", tones.pale),
        ("ink", 0x191619),
    ];
    let armature = format!("soak-{body}");
    commands
        .spawn((
            Soaker {
                resident: i,
                slot,
                animation: None,
            },
            SceneRoot(server.load(GltfAssetLabel::Scene(SPRINGS_SCENE).from_asset(CLIPS))),
            Visibility::Hidden,
            Transform::IDENTITY,
        ))
        .observe(
            move |ready: On<SceneInstanceReady>,
                  mut commands: Commands,
                  children: Query<&Children>,
                  nodes: Query<(&Name, Has<AnimationPlayer>)>,
                  meshes: Query<Option<&GltfMaterialName>, With<Mesh3d>>,
                  mut materials: ResMut<Assets<StandardMaterial>>,
                  mut graphs: ResMut<Assets<AnimationGraph>>,
                  mut rigs: Query<&mut Soaker>| {
                let Ok(mut rig) = rigs.get_mut(ready.entity) else {
                    return;
                };
                for entity in children.iter_descendants(ready.entity) {
                    let Ok((name, true)) = nodes.get(entity) else {
                        continue;
                    };
                    if name.as_str() != armature {
                        commands.entity(entity).insert(Visibility::Hidden);
                        continue;
                    }
                    let (graph, indices) = AnimationGraph::from_clips(clips.clone());
                    rig.animation = Some((entity, [indices[0], indices[1], indices[2]]));
                    commands
                        .entity(entity)
                        .insert(AnimationGraphHandle(graphs.add(graph)));
                    for child in children.iter_descendants(entity) {
                        if let Ok(material) = meshes.get(child) {
                            let mut child = commands.entity(child);
                            child.insert(NoFrustumCulling);
                            if let Some((_, slot)) =
                                material.and_then(|name| name.0.split_once("/slot:"))
                                && let Some(&(_, tint)) =
                                    wardrobe.iter().find(|&&(key, _)| key == slot)
                            {
                                child.insert(MeshMaterial3d(materials.add(color(tint))));
                            }
                        }
                    }
                }
            },
        );
}

pub fn update(
    mut commands: Commands,
    feed: Res<Feed>,
    server: Res<AssetServer>,
    mut figures: Query<(&Figure, &mut Visibility), Without<Soaker>>,
    mut rigs: Query<(Entity, &Soaker, &mut Visibility, &mut Transform)>,
    mut players: Query<&mut AnimationPlayer>,
) {
    use figure::FigureKind::*;
    // Keep a visitor on the same ledge spot when another resident leaves.
    // The simulation decides who can visit. These slots only space the rigs.
    let mut occupied = [false; 4];
    for (entity, rig, mut visibility, _) in &mut rigs {
        *visibility = Visibility::Hidden;
        if !feed
            .view
            .poses
            .get(rig.resident)
            .is_some_and(|pose| pose.springs_soak)
        {
            commands.entity(entity).despawn();
        } else {
            occupied[rig.slot] = true;
        }
    }
    for (Figure(i), mut figure_visibility) in &mut figures {
        let i = *i;
        let pose = &feed.view.poses[i];
        if !pose.springs_soak || *figure_visibility == Visibility::Hidden {
            continue;
        }
        let kind = figure::resident_kind(&feed.data, &feed.data.people[i]);
        let body = match kind {
            Human => "human",
            Wolf => "wolf",
            Fox => "fox",
            Lynx => "lynx",
            Bear => "bear",
            Otter => "otter",
            Seal => "seal",
            _ => continue,
        };
        let Some((_, rig, mut visibility, mut transform)) =
            rigs.iter_mut().find(|(_, rig, _, _)| rig.resident == i)
        else {
            if let Some(slot) = occupied.iter().position(|taken| !taken) {
                occupied[slot] = true;
                spawn(&mut commands, &server, &feed, i, kind, body, slot);
            }
            continue;
        };
        let progress = crate::progress(&feed.view, pose) as f32;
        if !(APPROACH..=1. - APPROACH).contains(&progress) {
            continue;
        }
        let Some((entity, clips)) = rig.animation else {
            continue;
        };
        let Ok(mut player) = players.get_mut(entity) else {
            continue;
        };

        // Frame ranges are the per-body clip lengths and slot-shift windows
        // in the shipped GLB. Shorter tracks hold at the end of the shared clip.
        let long_legs = matches!(kind, Human | Wolf);
        let (clip, seconds, shift) = if progress < TRANSITION {
            let t = (progress - APPROACH) / (TRANSITION - APPROACH);
            let frame = t * if long_legs { 314. } else { 440. };
            let shift_start = if long_legs { 214. } else { 340. };
            (0, frame / 30., (frame - shift_start) / 80.)
        } else if progress >= 1. - TRANSITION {
            let t = (progress - (1. - TRANSITION)) / (TRANSITION - APPROACH);
            let frame = t * if long_legs { 308. } else { 448. };
            (2, frame / 30., (66. - frame) / 56.)
        } else {
            let elapsed = (feed.view.visual_time() - pose.start as f64) as f32;
            (1, (elapsed * 2.).rem_euclid(8.), 1.)
        };
        let shift = shift.clamp(0., 1.);
        let shift = shift * shift * (3. - 2. * shift);
        transform.translation =
            pool_origin(&feed, pose.room) + Vec3::Z * (rig.slot as f32 - 1.5) * 0.85 * shift;
        if !player.is_playing_animation(clips[clip]) {
            player.stop_all().start(clips[clip]).pause();
        }
        player.play(clips[clip]).set_seek_time(seconds);
        *visibility = Visibility::Inherited;
        *figure_visibility = Visibility::Hidden;
    }
}
