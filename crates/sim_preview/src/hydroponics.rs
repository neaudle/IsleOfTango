//! Draw the cohort in its keeper's room and read the real household stores.

use bevy::prelude::*;
use bevy_egui::egui;
use sim_core::{Sim, greenhouse::{Crop, CropStage}};
use crate::{Feed, scene};

pub struct BedFrame {
    pub room: usize,
    keeper: usize,
    name: String,
    crop: Crop,
    stage: CropStage,
    seeds: usize,
    nutrient: usize,
    yield_item: usize,
    portions: usize,
    low_oxygen: bool,
    unfed: bool,
    power_interrupted: bool,
    coop: bool,
    offset: f32,
    packed: usize,
}

impl BedFrame {
    pub fn read(sim: &Sim) -> Vec<Self> {
        let state = sim.state();
        let count = |key: &str, item| {
            state
                .data
                .containers
                .iter()
                .position(|c| c.key == key)
                .and_then(|c| sim.container_item_count(c, item))
                .unwrap_or(0)
        };
        state
            .beds
            .iter()
            .map(|bed| {
                let home = state.data.people[bed.keeper].home;
                let coop = state.data.rooms[bed.room].key == sim_core::greenhouse::COOP_GREENHOUSE;
                let mains = bed.conditions.light == sim_core::greenhouse::BedLight::Daylight;
                let power_interrupted = coop && bed.power_interrupted(&state.power);
                Self {
                    coop,
                    power_interrupted,
                    offset: if !coop {
                        0.
                    } else if mains {
                        2.
                    } else {
                        -2.
                    },
                    packed: if coop {
                        count("reach-greenhouse-dispatch", bed.crop)
                    } else {
                        0
                    },
                    room: bed.room,
                    keeper: bed.keeper,
                    name: bed.name.clone(),
                    crop: bed.profile,
                    stage: bed.stage(),
                    seeds: bed.seeds,
                    nutrient: if coop {
                        count("reach-greenhouse-nutrients", bed.nutrient)
                    } else {
                        sim.stores_of(home, bed.nutrient)
                    },
                    yield_item: if coop {
                        count("reach-pantry", bed.crop)
                    } else {
                        sim.stores_of(home, bed.crop)
                    },
                    portions: state
                        .data
                        .item_id("green-salad")
                        .map_or(0, |item| sim.stores_of(home, item)),
                    low_oxygen: bed.conditions.oxygen < 25 || power_interrupted,
                    unfed: !coop && bed.sown && bed.fed_until <= state.clock.now,
                }
            })
            .collect()
    }
}

fn position(feed: &Feed, bed: &BedFrame) -> Vec3 {
    let room = &feed.data.rooms[bed.room];
    scene::center(room)
        + scene::facing(&feed.data, bed.room)
            * Vec3::new(bed.offset, 0.18, -(room.depth as f32 * 0.5 - 1.15).max(0.))
}

/// Whether the resident is at a grow bed with their hands in it: the leisure
/// gardener at the household tray, or anyone on the tend chore.
fn gardening(feed: &Feed, i: usize) -> Option<&BedFrame> {
    let a = &feed.view.poses[i];
    if a.act != sim_core::Act::Personal {
        return None;
    }
    let d = &feed.data;
    let tending = a.chore.is_some_and(|k| d.chores[k].kind == "tend")
        || (a.chore.is_none() && a.hobby.is_some_and(|h| d.hobby(h).key == "gardening"));
    if !tending {
        return None;
    }
    let beds = || feed.view.beds.iter().filter(|bed| bed.room == a.room);
    beds().find(|bed| bed.keeper == i).or_else(|| beds().next())
}

/// Where a gardener stands at the bed and the way they face (kernel
/// convention): at its front edge, turned to the crop. Two of a household
/// at one tray stand side by side.
pub fn tending(feed: &Feed, i: usize) -> Option<(Vec3, f64)> {
    let bed = gardening(feed, i)?;
    let a = &feed.view.poses[i];
    let rank = (0..i)
        .filter(|&j| feed.view.poses[j].room == a.room && gardening(feed, j).is_some())
        .count();
    let side = match rank {
        0 => 0.,
        n if n % 2 == 1 => 0.8,
        _ => -0.8,
    };
    let room = &feed.data.rooms[bed.room];
    let yaw = feed.data.yaw(bed.room);
    let at = scene::center(room)
        + scene::facing(&feed.data, bed.room)
            * Vec3::new(
                bed.offset + side,
                0.,
                -(room.depth as f32 * 0.5 - 1.15).max(0.) + 0.95,
            );
    // Facing the bed is facing the room's own -z.
    Some((at, std::f64::consts::FRAC_PI_2 - (yaw + std::f64::consts::PI)))
}

#[derive(Component)]
pub struct Foliage {
    bed: usize,
    leaf: usize,
}

#[derive(Component)]
pub struct HarvestCrate {
    bed: usize,
    first_bunch: usize,
}

#[derive(Component)]
pub struct PumpIndicator(usize);

#[derive(Resource)]
pub struct Materials {
    healthy: Handle<StandardMaterial>,
    stressed: Handle<StandardMaterial>,
    spent: Handle<StandardMaterial>,
    powered: Handle<StandardMaterial>,
    stopped: Handle<StandardMaterial>,
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if feed.view.beds.is_empty() {
        return;
    }
    let unit = meshes.add(Cuboid::from_size(Vec3::ONE));
    let leaf = meshes.add(Sphere::new(1.));
    let frame = materials.add(Color::srgb(0.20, 0.31, 0.29));
    let lid = materials.add(Color::srgb(0.67, 0.72, 0.66));
    let wood = materials.add(Color::srgb(0.53, 0.33, 0.16));
    let plug = materials.add(Color::srgb(0.23, 0.16, 0.11));
    let inks = Materials {
        healthy: materials.add(Color::srgb(0.29, 0.66, 0.24)),
        stressed: materials.add(Color::srgb(0.48, 0.53, 0.16)),
        spent: materials.add(Color::srgb(0.46, 0.30, 0.14)),
        powered: materials.add(StandardMaterial {
            base_color: Color::srgb(0.49, 0.90, 0.74),
            unlit: true,
            ..default()
        }),
        stopped: materials.add(Color::srgb(0.13, 0.23, 0.21)),
    };
    for (index, bed) in feed.view.beds.iter().enumerate() {
        commands
            .spawn((
                Transform::from_translation(position(&feed, bed))
                    .with_rotation(scene::facing(&feed.data, bed.room)),
                Visibility::Inherited,
                scene::Part {
                    room: bed.room,
                    roof: false,
                    wall: false,
                },
            ))
            .with_children(|parent| {
                let mut part = |at: Vec3, size: Vec3, material: &Handle<StandardMaterial>| {
                    parent.spawn((
                        Mesh3d(unit.clone()),
                        MeshMaterial3d(material.clone()),
                        Transform::from_translation(at).with_scale(size),
                    ));
                };
                if bed.coop {
                    part(Vec3::new(0., 0.48, 2.1), Vec3::new(2.1, 0.85, 0.9), &wood);
                    if bed.offset < 0. {
                        part(Vec3::new(0., 2.0, 0.), Vec3::new(2.50, 0.14, 0.65), &lid);
                        part(Vec3::new(0., 0.97, 2.1), Vec3::new(1.20, 0.12, 0.55), &plug);
                    }
                }
                part(Vec3::new(0., 0.50, 0.), Vec3::new(2.50, 0.92, 0.96), &frame);
                part(Vec3::new(0., 0.99, 0.), Vec3::new(2.60, 0.10, 1.03), &lid);
                for x in [-0.87, -0.29, 0.29, 0.87] {
                    part(Vec3::new(x, 1.06, 0.), Vec3::new(0.22, 0.08, 0.27), &plug);
                }
                if bed.coop && bed.offset > 0. {
                    for slot in 0..3 {
                        parent.spawn((
                            Mesh3d(unit.clone()),
                            MeshMaterial3d(wood.clone()),
                            Transform::from_xyz((slot as f32 - 1.) * 0.63, 1.03, 2.1)
                                .with_scale(Vec3::new(0.57, 0.30, 0.68)),
                            Visibility::Hidden,
                            HarvestCrate {
                                bed: index,
                                first_bunch: slot * 4,
                            },
                        ));
                        for bunch in 0..4 {
                            let x = (slot as f32 - 1.) * 0.63
                                + if bunch % 2 == 0 { -0.13 } else { 0.13 };
                            let z = if bunch < 2 { 1.95 } else { 2.25 };
                            parent.spawn((
                                Mesh3d(leaf.clone()),
                                MeshMaterial3d(inks.healthy.clone()),
                                Transform::from_xyz(x, 1.21, z)
                                    .with_scale(Vec3::new(0.12, 0.11, 0.15)),
                                Visibility::Hidden,
                                HarvestCrate {
                                    bed: index,
                                    first_bunch: slot * 4 + bunch,
                                },
                            ));
                        }
                    }
                }
                if bed.coop {
                    parent.spawn((
                        Mesh3d(unit.clone()),
                        MeshMaterial3d(inks.powered.clone()),
                        Transform::from_xyz(0., 0.73, 0.49).with_scale(Vec3::new(0.52, 0.17, 0.05)),
                        PumpIndicator(index),
                    ));
                    // The aisle light keeps both benches readable when one pump stops.
                    parent.spawn((
                        PointLight {
                            intensity: 220_000.,
                            range: 4.0,
                            ..default()
                        },
                        Transform::from_xyz(0., 2.6, 0.8),
                    ));
                }
                for x in [-0.87, -0.29, 0.29, 0.87] {
                    parent
                        .spawn((Transform::from_xyz(x, 1.09, 0.), Visibility::Inherited))
                        .with_children(|plant| {
                            for n in 0..5 {
                                plant.spawn((
                                    Mesh3d(leaf.clone()),
                                    MeshMaterial3d(inks.healthy.clone()),
                                    Transform::default(),
                                    Visibility::Hidden,
                                    Foliage {
                                        bed: index,
                                        leaf: n,
                                    },
                                ));
                            }
                        });
                }
            });
    }
    commands.insert_resource(inks);
}

pub fn show(
    feed: Res<Feed>,
    inks: Option<Res<Materials>>,
    mut leaves: Query<(
        &Foliage,
        &mut Visibility,
        &mut Transform,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
    mut crates: Query<(&HarvestCrate, &mut Visibility), Without<Foliage>>,
    mut indicators: Query<
        (&PumpIndicator, &mut MeshMaterial3d<StandardMaterial>),
        Without<Foliage>,
    >,
) {
    let Some(inks) = inks else { return };
    for (indicator, mut material) in &mut indicators {
        if let Some(bed) = feed.view.beds.get(indicator.0) {
            material.0 = if bed.power_interrupted {
                inks.stopped.clone()
            } else {
                inks.powered.clone()
            };
        }
    }
    for (crate_, mut visibility) in &mut crates {
        *visibility = if feed
            .view
            .beds
            .get(crate_.bed)
            .is_some_and(|bed| bed.packed > crate_.first_bunch)
        {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for (leaf, mut visibility, mut transform, mut material) in &mut leaves {
        let Some(bed) = feed.view.beds.get(leaf.bed) else {
            continue;
        };
        let (size, count) = match bed.stage {
            CropStage::Empty | CropStage::Germinating => (0., 0),
            CropStage::Seedling => (0.10, 2),
            CropStage::Leafing => (0.19, 3),
            CropStage::Mature => (0.24, 4),
            CropStage::Harvestable => (0.28, 5),
            CropStage::Regrowing => (0.16, 3),
            CropStage::Senescent => (0.22, 3),
        };
        if leaf.leaf >= count {
            *visibility = Visibility::Hidden;
            continue;
        }
        *visibility = Visibility::Inherited;
        let angle = leaf.leaf as f32 * 2.4;
        let reach = size * (0.45 + leaf.leaf as f32 * 0.14);
        transform.translation = Vec3::new(angle.cos() * reach, size * 0.62, angle.sin() * reach);
        let tilt = if bed.low_oxygen || bed.unfed {
            -0.65
        } else {
            0.36
        };
        transform.rotation = Quat::from_rotation_y(-angle) * Quat::from_rotation_z(tilt);
        transform.scale = Vec3::new(size, size * 0.28, size * 0.54);
        material.0 = if bed.stage == CropStage::Senescent {
            &inks.spent
        } else if bed.low_oxygen || bed.unfed {
            &inks.stressed
        } else {
            &inks.healthy
        }
        .clone();
    }
}


pub(crate) fn crops(ui: &mut egui::Ui, feed: &Feed, room: usize) {
    for bed in feed.view.beds.iter().filter(|bed| bed.room == room) {
        let keeper = &feed.data.people[bed.keeper].name;
        let title = if bed.coop {
            bed.name.clone()
        } else {
            format!("{keeper}’s {} bed", bed.crop.name().to_lowercase())
        };
        ui.strong(format!("{title} · {}", bed.stage.label(bed.crop)));
        if bed.power_interrupted {
            ui.label("Power interrupted · growing by daylight.");
        } else if bed.low_oxygen {
            ui.label("Low oxygen at the roots.");
        }
        if bed.unfed {
            ui.label("The last nutrient dose has run out.");
        }
    }
}

pub(crate) fn supplies(ui: &mut egui::Ui, feed: &Feed, room: usize) {
    let mut beds = feed.view.beds.iter().filter(|bed| bed.room == room).peekable();
    if let Some(bed) = beds.peek().filter(|bed| bed.coop) {
        // Both basil benches draw from the same locker and dispatch crate.
        ui.label(format!("{} nutrient doses · {} bunches packed · {} at the co-op shop",
            bed.nutrient, bed.packed, bed.yield_item));
    }
    for bed in beds {
        ui.label(format!("{} · {} seed lots", bed.name, bed.seeds));
        if !bed.coop {
            let item = match bed.crop {
                Crop::Lettuce => "salad greens",
                Crop::Basil => "fresh basil",
                Crop::Tomato => "ripe tomatoes",
            };
            ui.label(format!("{} nutrient doses · {} {item} in store", bed.nutrient, bed.yield_item));
            if bed.crop == Crop::Lettuce {
                ui.label(format!("{} salad portions", bed.portions));
            }
        }
    }
}
