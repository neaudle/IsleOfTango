//! Draw the cohort in its keeper's room and read the real household stores.

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use sim_core::{
    ChoreStage, Payload, Sim,
    greenhouse::{COMPARE_AFTER_SOWING, Crop, CropStage},
};

use crate::{Feed, View, scene};

pub fn feed(seed: u64, shot: &str) -> Option<Feed> {
    let sim = preset(seed, shot)?;
    let state = sim.state();
    let bed = &state.beds[0];
    let keeper = &state.data.people[bed.keeper];
    let home = &state.data.rooms[keeper.home];
    let minute = state.clock.now;
    let stock = BedFrame::read(&sim);
    println!(
        "Hydroponics {shot}, seed {seed}, minute {minute}: {} at {} ({}), {} greens, {} salad portions",
        keeper.name, home.name, home.key, stock[0].yield_item, stock[0].portions
    );
    for (at, event) in &stock[0].trail {
        println!("  minute {at}: {event}");
    }
    Some(Feed::from_sim(seed, sim, minute))
}

fn preset(seed: u64, shot: &str) -> Option<Sim> {
    if matches!(
        shot,
        "household"
            | "household-sown"
            | "household-ripe"
            | "household-cut"
            | "household-kitchen"
            | "household-dinner"
    ) {
        let mut sim = Sim::hydroponic_home(seed)?;
        let home = sim.state().beds[0].room;
        let salad = sim.state().data.item_id("green-salad")?;
        let reached = |sim: &Sim| {
            match shot {
            "household" => true,
            "household-sown" => sim.state().beds[0].stage() == CropStage::Germinating,
            "household-ripe" => sim.state().beds[0].stage() == CropStage::Harvestable,
            "household-cut" => sim.state().beds[0].harvests > 0,
            "household-kitchen" => household_chore(sim, home, "toss-a-green-salad").is_some(),
            "household-dinner" => sim.state().events.iter().rev().any(|event| {
                event.room == home
                    && event.kind == "use"
                    && matches!(event.payload, Payload::Item { item, used: true, .. } if item == salad)
            }),
            _ => false,
        }
        };
        let days = if matches!(shot, "household-kitchen" | "household-dinner") {
            18
        } else {
            4
        };
        while !reached(&sim) && sim.state().clock.now < days * 1440 {
            sim.advance(sim.state().clock.now + 5);
        }
        return reached(&sim).then_some(sim);
    }
    let mut sim = Sim::hydroponic_scene(seed, shot == "low-oxygen")?;
    let after = match shot {
        "sown" => 30,
        "seedlings" => 180,
        "leafing" => 450,
        "mature" => 660,
        "ready" | "low-oxygen" | "tending" | "cut" | "salad" | "dinner" => COMPARE_AFTER_SOWING,
        _ => return None,
    };
    let sown_at = sim.state().beds.first()?.since;
    sim.advance(sown_at + after);
    let reached = match shot {
        "tending" => sim.hydroponic_demo_tending(),
        "cut" => sim.hydroponic_demo_harvest(false),
        "salad" => sim.hydroponic_demo_harvest(true),
        "dinner" => sim.hydroponic_demo_dinner(),
        _ => true,
    };
    reached.then_some(sim)
}

fn household_chore(sim: &Sim, room: usize, key: &str) -> Option<usize> {
    let data = &sim.state().data;
    sim.active_residents().find_map(|person| {
        let agent = sim.get(person.id);
        (agent.room == room
            && agent.act == sim_core::Act::Personal
            && agent
                .chore_run
                .is_some_and(|chore| data.chores[chore].key == key))
        .then_some(person.id)
    })
}

pub struct BedFrame {
    pub room: usize,
    pub keeper: usize,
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
    trail: Vec<(u64, String)>,
    tending: Option<usize>,
    tossing: Option<usize>,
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
                    tending: (!coop)
                        .then(|| household_chore(sim, bed.room, "tend-the-grow-bed"))
                        .flatten(),
                    tossing: (!coop)
                        .then(|| household_chore(sim, home, "toss-a-green-salad"))
                        .flatten(),
                    trail: {
                        let salad = state.data.item_id("green-salad");
                        let mut trail = Vec::new();
                        for event in &state.events {
                            let at_bed = event.room == bed.room;
                            let at_home = event.room == home
                                && state
                                    .data
                                    .people
                                    .get(event.actor)
                                    .is_some_and(|p| p.home == home);
                            let include = match event.payload {
                                Payload::Chore { chore, stage, .. } => {
                                    let key = state.data.chores[chore].key.as_str();
                                    (at_bed
                                        && key == "tend-the-grow-bed"
                                        && matches!(stage, ChoreStage::Begun | ChoreStage::Resumed))
                                        || (!coop
                                            && at_home
                                            && key == "toss-a-green-salad"
                                            && matches!(
                                                stage,
                                                ChoreStage::Begun | ChoreStage::Done
                                            ))
                                }
                                Payload::Item {
                                    item,
                                    container: Some(store),
                                    used: false,
                                    ..
                                } if !coop
                                    && at_home
                                    && Some(item) == salad
                                    && event.kind == "take"
                                    && Some(store) == sim.larder(home) =>
                                {
                                    trail.push((
                                        event.time,
                                        format!(
                                            "{} took green salad from the {}",
                                            state.data.people[event.actor].name,
                                            state.data.containers[store].name
                                        ),
                                    ));
                                    false
                                }
                                Payload::Item {
                                    item, used: true, ..
                                } if !coop
                                    && at_home
                                    && Some(item) == salad
                                    && event.kind == "use" =>
                                {
                                    trail.push((
                                        event.time,
                                        format!(
                                            "{} ate a green salad at home",
                                            state.data.people[event.actor].name
                                        ),
                                    ));
                                    false
                                }
                                _ => {
                                    let tended = at_bed
                                        && event.system == "greenhouse"
                                        && event.detail.contains(&bed.name);
                                    tended
                                }
                            };
                            if include {
                                trail.push((event.time, event.detail.clone()));
                            }
                        }
                        trail.drain(..trail.len().saturating_sub(8));
                        trail
                    },
                }
            })
            .collect()
    }
}

pub fn position(feed: &Feed, bed: &BedFrame) -> Vec3 {
    let room = &feed.data.rooms[bed.room];
    scene::center(room)
        + scene::facing(&feed.data, bed.room)
            * Vec3::new(bed.offset, 0.18, -(room.depth as f32 * 0.5 - 1.15).max(0.))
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

pub fn ui(
    mut contexts: EguiContexts,
    feed: Res<Feed>,
    view: Res<View>,
    camera: Single<(&Camera, &GlobalTransform), With<crate::pip::MainCam>>,
) -> Result {
    let Some(room) = view.room.filter(|_| view.inspect) else {
        return Ok(());
    };
    let ctx = contexts.ctx_mut()?;
    for (index, bed) in feed
        .view
        .beds
        .iter()
        .filter(|bed| bed.room == room)
        .enumerate()
    {
        let keeper = &feed.data.people[bed.keeper].name;
        let (cam, transform) = *camera;
        let kitchen = table_position(&feed, room);
        let mut open_trail = false;
        for (label, point, visible) in [
            (
                if bed.coop {
                    bed.name.as_str()
                } else {
                    "Grow bed"
                },
                position(&feed, bed) + Vec3::Y * 1.25,
                true,
            ),
            (
                "Propagation bench",
                position(&feed, bed) + scene::facing(&feed.data, room) * Vec3::new(0., 1.1, 2.1),
                bed.coop && bed.offset < 0.,
            ),
            (
                "Harvest bench",
                position(&feed, bed) + scene::facing(&feed.data, room) * Vec3::new(0., 1.1, 2.1),
                bed.coop && bed.offset > 0.,
            ),
            (
                "Salad greens",
                kitchen - scene::facing(&feed.data, room) * Vec3::X * 0.65,
                bed.crop == Crop::Lettuce && bed.yield_item > 0,
            ),
            (
                "Green salad",
                kitchen + scene::facing(&feed.data, room) * Vec3::X * 0.2,
                bed.crop == Crop::Lettuce && bed.portions > 0,
            ),
        ] {
            if !visible {
                continue;
            }
            let Ok(point) = cam.world_to_viewport(transform, point) else {
                continue;
            };
            let point = egui::pos2(point.x, point.y);
            if ctx.content_rect().contains(point) {
                open_trail |= egui::Area::new(egui::Id::new(("grow-bed-object", index, label)))
                    .fixed_pos(point)
                    .pivot(egui::Align2::CENTER_BOTTOM)
                    .show(ctx, |ui| ui.button(label).clicked())
                    .inner;
            }
        }
        egui::Window::new(format!("{keeper}’s {}", bed.name))
            .id(egui::Id::new(("grow-bed", index)))
            .anchor(
                egui::Align2::RIGHT_TOP,
                egui::vec2(-18., 78. + 155. * index as f32),
            )
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.set_max_width(300.);
                ui.strong(format!(
                    "{} · {}",
                    bed.crop.name(),
                    bed.stage.label(bed.crop)
                ));
                if let Some(actor) = bed.tending {
                    ui.label(format!(
                        "{} is tending the bed",
                        feed.data.people[actor].name
                    ));
                }
                if let Some(actor) = bed.tossing {
                    ui.label(format!(
                        "{} is tossing a green salad",
                        feed.data.people[actor].name
                    ));
                }
                if bed.low_oxygen {
                    ui.label("Low oxygen at the roots");
                }
                if bed.unfed {
                    ui.label("The last nutrient dose has run out");
                }
                ui.label(format!(
                    "{} seed lots in the tin · {} nutrient doses in store",
                    bed.seeds, bed.nutrient
                ));
                let item = match bed.crop {
                    Crop::Lettuce => "salad greens",
                    Crop::Basil => "fresh basil",
                    Crop::Tomato => "ripe tomatoes",
                };
                if bed.coop {
                    ui.label(format!(
                        "{} bunches packed · {} at the co-op shop",
                        bed.packed, bed.yield_item
                    ));
                } else {
                    ui.label(format!(
                        "{} {item} in store · {} salad portions",
                        bed.yield_item, bed.portions
                    ));
                }
                egui::CollapsingHeader::new(if bed.coop {
                    "Greenhouse shifts"
                } else {
                    "Bed and household meals"
                })
                .default_open(true)
                .open(open_trail.then_some(true))
                .show(ui, |ui| {
                    for (minute, line) in &bed.trail {
                        ui.label(format!(
                            "Day {} · {:02}:{:02} · {line}",
                            minute / 1440 + 1,
                            minute / 60 % 24,
                            minute % 60
                        ));
                    }
                });
            });
    }
    Ok(())
}

/// The household goods already use this kitchen table to stage larder stock.
pub fn table_position(feed: &Feed, room: usize) -> Vec3 {
    let r = &feed.data.rooms[room];
    let table = crate::furniture::home_table(Vec2::new(r.width as f32, r.depth as f32));
    scene::center(r)
        + scene::facing(&feed.data, room)
            * Vec3::new(table.x, crate::interior::FLOOR + 1.15, table.y)
}

#[test]
fn bed_to_dinner_presets_read_live_stock() {
    for (shot, greens) in [("tending", 0), ("cut", 2), ("salad", 0), ("dinner", 0)] {
        let sim = preset(42, shot).unwrap_or_else(|| panic!("{shot} was not reached"));
        let frames = BedFrame::read(&sim);
        let bed = &frames[0];
        assert_eq!(bed.yield_item, greens, "{shot}");
        match shot {
            "tending" | "cut" => assert_eq!(bed.portions, 0, "{shot}"),
            "salad" => {
                let state = sim.state();
                let home = state.data.people[bed.keeper].home;
                let larder = sim.larder(home).unwrap();
                let salad = state.data.item_id("green-salad").unwrap();
                let cooked = state
                    .events
                    .iter()
                    .rfind(|event| {
                        event.actor == bed.keeper && event.room == home
                            && matches!(event.payload, Payload::Chore { chore, stage: ChoreStage::Done, .. }
                                if state.data.chores[chore].key == "toss-a-green-salad")
                    })
                    .expect("the keeper cooked their greens");
                let served: usize = state
                    .events
                    .iter()
                    .filter(|event| event.id > cooked.id && event.kind == "take")
                    .filter_map(|event| match event.payload {
                        Payload::Item {
                            item,
                            container: Some(store),
                            quantity,
                            used: false,
                        } if item == salad && store == larder => Some(quantity),
                        _ => None,
                    })
                    .sum();
                let stocked = sim.container_item_count(larder, salad).unwrap();
                assert_eq!(
                    bed.portions, stocked,
                    "show the portions still in the larder"
                );
                assert!(stocked > 0, "the salad shot has a portion to show");
                assert_eq!(stocked + served, 2, "the batch made two portions");
            }
            "dinner" => {
                let keeper = &sim.state().data.people[bed.keeper].name;
                assert!(
                    bed.trail
                        .iter()
                        .any(|(_, line)| line == &format!("{keeper} ate a green salad at home"))
                );
            }
            _ => unreachable!(),
        }
    }
}
