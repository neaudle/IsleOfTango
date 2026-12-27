//! The island's animals, at the kernel's wildlife habitats and wherever
//! else they would be: seals on the haul-out, gulls on every pier and
//! strand and over the nesting stack, shoals under the surface.
mod gull;
mod loft;
mod seal;
use crate::{
    bridge::{Feed, Frame},
    scene::world,
    terrain, water,
};
use bevy::{light::NotShadowCaster, mesh::skinning::SkinnedMeshInverseBindposes, prelude::*};
use sim_core::{
    Act,
    ecology::{Fauna, Habitat, Visibility as Sighting},
};

#[derive(Component)]
pub struct Animal {
    site: usize,
    member: u8,
}

pub fn center(site: Habitat) -> Vec3 {
    let mut at = world(site.center);
    if site.fauna == Fauna::Shoals {
        at.y = water::LEVEL + 0.12;
    }
    at
}

pub fn observed(frame: &Frame, resident: usize) -> Option<(Habitat, Sighting)> {
    let pose = frame.poses.get(resident)?;
    (pose.act == Act::Personal && pose.wildwatch == Some(pose.room))
        .then(|| {
            frame
                .wildlife
                .iter()
                .copied()
                .find(|(site, _)| site.room == pose.room)
        })
        .flatten()
}

pub fn outing(data: &sim_core::Content, frame: &Frame, who: usize) -> Option<String> {
    let pose = frame.poses.get(who)?;
    let room = pose.wildwatch?;
    let (site, view) = frame.wildlife.iter().find(|(site, _)| site.room == room)?;
    let fauna = site.fauna.name();
    let place = &data.rooms[room].name;
    Some(match pose.act {
        Act::Travel => format!("heading to {place} to look for {fauna}"),
        Act::Personal if matches!(view, Sighting::Visible(_)) => {
            format!("watching {fauna} at {place}")
        }
        Act::Personal => format!("looking for {fauna} at {place}"),
        _ => return None,
    })
}


/// How close a watcher goes to the animals they came to see, in metres.
/// Outside the distance at which a seal lifts its head.
const WATCH_FROM: f32 = 13.;
/// Walking pace out to the watching place and back, metres a second.
const STROLL: f32 = 1.3;

/// Someone who came to watch seals walks out to where they can see them,
/// stands there, and walks back before they leave. `at` is where the island
/// has them: the middle of the strand.
pub fn watcher_pose(feed: &Feed, who: usize, at: Vec3) -> Option<(Vec3, Option<f64>, bool)> {
    let f = &feed.view;
    let (site, seen) = observed(f, who)?;
    if site.fauna != Fauna::Seals || !matches!(seen, Sighting::Visible(_)) {
        return None;
    }
    let seals = center(site);
    let apart = (at - seals).with_y(0.);
    let far = apart.length();
    if far <= WATCH_FROM || far > 400. {
        return None;
    }
    let back = apart / far;
    // Dry ground at the watching distance, further back if the tide is in.
    let dry = |p: Vec3| {
        terrain::surface(&feed.ground, f64::from(p.x), f64::from(p.z)) as f32
            > water::surface_height(f.minute) + 0.4
    };
    let stand = (0..8)
        .map(|k| seals + back * (WATCH_FROM + 3. * k as f32).min(far))
        .find(|p| dry(*p))?;
    let way = (stand - at).with_y(0.);
    let length = way.length().max(0.01);
    let pose = &f.poses[who];
    let now = f.visual_time();
    let walked = (now - pose.start as f64) * 60. * f64::from(STROLL);
    let left = (pose.end as f64 - now) * 60. * f64::from(STROLL);
    // Stay at least a moment between arriving and turning back.
    let out = (walked.min(left) as f32 / length).clamp(0., 1.);
    let mut here = at + way * out;
    here.y = feed.ground.reach_walk_height(here.x.into(), here.z.into(), here.y);
    let walking = out < 1.;
    let toward = if !walking || walked <= left { -back } else { back };
    Some((here, Some(f64::from(toward.z.atan2(toward.x))), walking))
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut binds: ResMut<Assets<SkinnedMeshInverseBindposes>>,
) {
    let seals = seal::Art::new(&mut meshes, &mut materials, &mut binds);
    let gulls = gull::Art::new(&mut meshes, &mut materials);
    let flocks = gull::Flocks::find(&feed);
    gull::spawn_puppets(&mut commands, &gulls);
    for (flock, group) in flocks.0.iter().enumerate() {
        for index in 0..group.birds {
            gull::spawn(&mut commands, &gulls, flock, index);
        }
    }
    let round = meshes.add(Sphere::new(0.5).mesh().ico(2).unwrap());
    let mut paint = |r, g, b| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            perceptual_roughness: 0.83,
            ..default()
        })
    };
    let fish = paint(0.25, 0.45, 0.48);
    let glint = paint(0.64, 0.78, 0.77);
    for (site, (habitat, _)) in feed.view.wildlife.iter().enumerate() {
        match habitat.fauna {
            // The colony is a flock like any other.
            Fauna::Seabirds => {}
            Fauna::Seals => {
                let (grown, pups) = seal::most(habitat.fauna);
                for index in 0..grown {
                    seal::spawn(&mut commands, &seals, site, index, false);
                }
                for index in 0..pups {
                    seal::spawn(&mut commands, &seals, site, index, true);
                }
            }
            Fauna::Shoals => {
                for member in 0..habitat.fauna.members() {
                    commands
                        .spawn((
                            Animal { site, member },
                            Transform::from_translation(center(*habitat)),
                            Visibility::Hidden,
                        ))
                        .with_children(|animal| {
                            for (material, at, size) in [
                                (&fish, Vec3::ZERO, Vec3::new(0.16, 0.08, 0.56)),
                                (
                                    &glint,
                                    Vec3::new(0.03, 0.028, 0.03),
                                    Vec3::new(0.09, 0.02, 0.3),
                                ),
                            ] {
                                animal.spawn((
                                    Mesh3d(round.clone()),
                                    MeshMaterial3d(material.clone()),
                                    Transform::from_translation(at).with_scale(size),
                                    NotShadowCaster,
                                ));
                            }
                        });
                }
            }
        }
    }
    commands.insert_resource(flocks);
}

/// The shoals circle under the surface on the island's own clock, so going
/// back to a minute shows the same water.
pub fn animate(
    feed: Res<Feed>,
    mut animals: Query<(&Animal, &mut Transform, &mut Visibility)>,
) {
    let seconds = (feed.view.visual_time() % 120.) as f32 * 60.;
    for (animal, mut transform, mut visibility) in &mut animals {
        let (site, condition) = feed.view.wildlife[animal.site];
        let visible = matches!(condition, Sighting::Visible(n) if animal.member < n);
        visibility.set_if_neq(if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if !visible {
            continue;
        }
        let k = f32::from(animal.member);
        let orbit = seconds * std::f32::consts::TAU / 24. + k * 0.24;
        let radius = 1.8 + k * 0.44;
        transform.translation = center(site)
            + Vec3::new(
                radius * orbit.cos(),
                0.17 * (2. * orbit).sin(),
                radius * orbit.sin(),
            );
        transform.rotation = Quat::from_rotation_y(-orbit);
    }
}

pub(crate) use gull::animate as animate_gulls;
pub(crate) use gull::{Flown, PUPPETS, Puppet, Wings, fly_puppets};
pub(crate) type Gull = gull::Gull;
pub(crate) use seal::animate as animate_seals;
