//! Small procedural silhouettes at the kernel's wildlife habitats.
use crate::{
    bridge::{Feed, Frame},
    scene::world,
    terrain, water,
};
use bevy::{light::NotShadowCaster, prelude::*};
use sim_core::{
    Act,
    ecology::{Fauna, Habitat, HuntStage, Visibility as Sighting},
};

#[derive(Component)]
pub struct Animal {
    site: usize,
    member: u8,
}

#[derive(Component)]
pub struct Wing {
    side: f32,
    phase: f32,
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
    if let Some(stage) = pose.hunt {
        return Some(
            match stage {
                HuntStage::Outbound => "walking to Upper Meadow on the Bay's weekly hunting permit",
                HuntStage::InMeadow => "out on a licensed hunt at Upper Meadow",
                HuntStage::CarryingHome => "carrying a meadow hare home for supper",
            }
            .into(),
        );
    }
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

pub fn capture_fauna(stage: &str) -> Fauna {
    match stage {
        "birds" => Fauna::Seabirds,
        "shoals" => Fauna::Shoals,
        _ => Fauna::Seals,
    }
}

pub fn capture_scene(seed: u64, stage: &str) -> sim_core::Sim {
    if stage.starts_with("hunt-") {
        let (mut sim, resident) =
            sim_core::Sim::meadow_hunt_scene(seed, stage == "hunt-closed", stage == "hunt-sparse");
        let start = sim.state().clock.now;
        if stage == "hunt-outbound" {
            sim.advance(start + 1);
        } else if matches!(stage, "hunt-cargo" | "hunt-delivery") {
            for minute in start + 1..=start + 170 {
                sim.advance(minute);
                let ready = if stage == "hunt-cargo" {
                    sim.hunt_stage(resident) == Some(HuntStage::CarryingHome)
                } else {
                    sim.state()
                        .events
                        .iter()
                        .rev()
                        .take_while(|e| e.time == minute)
                        .any(|e| e.system == "hunting" && e.kind == "delivery")
                };
                if ready {
                    break;
                }
            }
        }
        let outing = sim.get(resident);
        if matches!(stage, "hunt-outbound" | "hunt-cargo") && outing.act == Act::Travel {
            let midpoint = (outing.start + outing.end) / 2;
            if midpoint > sim.state().clock.now {
                sim.advance(midpoint);
            }
        }
        return sim;
    }
    let mut sim = sim_core::Sim::wildlife_scene(seed, capture_fauna(stage), stage != "spring");
    let start = sim.state().clock.now;
    if stage == "outbound" {
        sim.advance(start + 1);
        let midway = sim.active_residents().find_map(|resident| {
            let agent = sim.get(resident.id);
            let outing = agent
                .plan
                .as_ref()
                .and_then(|p| p.why.as_ref())
                .is_some_and(|why| why.provider == sim_core::ecology::WILDWATCH);
            (agent.act == Act::Travel && outing).then(|| (agent.start + agent.end) / 2)
        });
        if let Some(minute) = midway {
            sim.advance(minute);
        }
    } else if stage == "sighting" {
        for minute in start + 1..=start + 90 {
            sim.advance(minute);
            if sim
                .state()
                .events
                .iter()
                .rev()
                .take_while(|e| e.time == minute)
                .any(|e| e.system == "nature" && e.kind == "observed")
            {
                break;
            }
        }
    }
    sim
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let round = meshes.add(Sphere::new(0.5).mesh().ico(2).unwrap());
    let mut paint = |r, g, b| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            perceptual_roughness: 0.83,
            ..default()
        })
    };
    let feather = paint(0.93, 0.92, 0.88);
    let wing = paint(0.42, 0.47, 0.5);
    let seal = paint(0.29, 0.25, 0.21);
    let fish = paint(0.25, 0.45, 0.48);
    let glint = paint(0.64, 0.78, 0.77);
    for (site, (habitat, _)) in feed.view.wildlife.iter().enumerate() {
        for member in 0..habitat.fauna.members() {
            commands
                .spawn((
                    Animal { site, member },
                    Transform::from_translation(center(*habitat)),
                    Visibility::Hidden,
                ))
                .with_children(|animal| {
                    let mut part = |material: &Handle<StandardMaterial>, at: Vec3, size: Vec3| {
                        animal.spawn((
                            Mesh3d(round.clone()),
                            MeshMaterial3d(material.clone()),
                            Transform::from_translation(at).with_scale(size),
                            NotShadowCaster,
                        ));
                    };
                    match habitat.fauna {
                        Fauna::Seabirds => {
                            part(&feather, Vec3::ZERO, Vec3::new(0.19, 0.19, 0.51));
                            part(&feather, Vec3::new(0., 0.035, 0.26), Vec3::splat(0.14));
                            for side in [-1., 1.] {
                                animal
                                    .spawn((
                                        Wing {
                                            side,
                                            phase: f32::from(member) * 1.7,
                                        },
                                        Transform::from_xyz(side * 0.07, 0., 0.02),
                                        Visibility::Inherited,
                                    ))
                                    .with_children(|joint| {
                                        joint.spawn((
                                            Mesh3d(round.clone()),
                                            MeshMaterial3d(wing.clone()),
                                            Transform::from_xyz(side * 0.31, 0., -0.06)
                                                .with_rotation(Quat::from_rotation_y(side * 0.21))
                                                .with_scale(Vec3::new(0.71, 0.043, 0.23)),
                                            NotShadowCaster,
                                        ));
                                    });
                            }
                        }
                        Fauna::Seals => {
                            part(&seal, Vec3::new(0., 0.19, 0.), Vec3::new(0.68, 0.46, 1.65));
                            part(
                                &seal,
                                Vec3::new(0., 0.30, 0.72),
                                Vec3::new(0.34, 0.36, 0.52),
                            );
                            for side in [-1., 1.] {
                                part(
                                    &seal,
                                    Vec3::new(side * 0.19, 0.075, -0.8),
                                    Vec3::new(0.27, 0.13, 0.54),
                                );
                            }
                        }
                        Fauna::Shoals => {
                            part(&fish, Vec3::ZERO, Vec3::new(0.16, 0.08, 0.56));
                            part(
                                &glint,
                                Vec3::new(0.03, 0.028, 0.03),
                                Vec3::new(0.09, 0.02, 0.3),
                            );
                        }
                    }
                });
        }
    }
}

pub fn animate(
    feed: Res<Feed>,
    drawn: Option<Res<terrain::HillsideGround>>,
    mut animals: Query<(&Animal, &mut Transform, &mut Visibility), Without<Wing>>,
    mut wings: Query<(&Wing, &mut Transform), Without<Animal>>,
) {
    // Use simulation time so seeking back or loading the same minute gives
    // the same pose. Fractional minutes smooth motion between published frames.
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
        let phase = k * 2.39996;
        let mut at = center(site);
        let yaw = match site.fauna {
            Fauna::Seabirds => {
                let orbit = seconds * std::f32::consts::TAU / 40. + phase;
                let radius = 7. + 1.3 * k;
                at += Vec3::new(
                    orbit.cos() * radius,
                    0.8 * k + 1.4 * (2. * orbit).sin(),
                    orbit.sin() * radius,
                );
                at.y =
                    at.y.max(terrain::surface(&feed.ground, at.x as f64, at.z as f64) as f32 + 3.);
                -orbit
            }
            Fauna::Seals => {
                let radius = k.sqrt() * 1.4;
                at += Vec3::new(phase.cos() * radius, 0., phase.sin() * radius);
                // Lie on the sand as drawn, not under the coarse triangles.
                let (x, z) = (f64::from(at.x), f64::from(at.z));
                at.y = match drawn.as_deref() {
                    Some(drawn) => terrain::drawn_surface(&feed.ground, drawn, x, z),
                    None => terrain::surface(&feed.ground, x, z),
                } as f32;
                phase
            }
            Fauna::Shoals => {
                let orbit = seconds * std::f32::consts::TAU / 24. + k * 0.24;
                let radius = 1.8 + k * 0.44;
                at += Vec3::new(
                    radius * orbit.cos(),
                    0.17 * (2. * orbit).sin(),
                    radius * orbit.sin(),
                );
                -orbit
            }
        };
        transform.translation = at;
        transform.rotation = Quat::from_rotation_y(yaw);
    }
    for (wing, mut transform) in &mut wings {
        transform.rotation = Quat::from_rotation_z(
            wing.side * (seconds * std::f32::consts::TAU * 2. + wing.phase).sin() * 0.58,
        );
    }
}
