//! Geometry and site status read from the authoritative construction project.
use crate::{View, bridge::Feed, scene, style::color};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use sim_core::{Act, BuildStage, ConstructionView};

/// Heading of the site's own frame: the yard's facing, turned half round when
/// needed so its local -Z (the back) points away from the room the yard opens
/// onto. A yard with a loft keeps the stair yaw of 0, which can put its -Z on
/// the market walk side, where the road comes in.
fn yaw(data: &sim_core::Content, id: usize) -> f32 {
    let room = &data.rooms[id];
    let walk = &data.rooms[room.parent];
    let yaw = data.yaw(id) as f32;
    let toward = Vec3::new((walk.x - room.x) as f32, 0., (walk.y - room.y) as f32);
    if (Quat::from_rotation_y(yaw) * Vec3::NEG_Z).dot(toward) > 0. {
        yaw + std::f32::consts::PI
    } else {
        yaw
    }
}

fn facing(data: &sim_core::Content, room: usize) -> Quat {
    Quat::from_rotation_y(yaw(data, room))
}

/// The shelter stands 9 m in from the back edge of its yard, away from the
/// market walk, so it follows the authored yard depth instead of a fixed
/// offset and leaves the road's entrance onto the yard open.
pub fn center(data: &sim_core::Content, site: ConstructionView) -> Vec3 {
    site_center(data, site.room)
}

fn site_center(data: &sim_core::Content, id: usize) -> Vec3 {
    let room = &data.rooms[id];
    let back = room.depth as f32 / 2. - 9.;
    scene::center(room) + facing(data, id) * Vec3::new(0., 0., -back)
}

pub fn frame(view: &mut View, feed: &Feed, site: ConstructionView) {
    view.aim = center(&feed.data, site);
    view.focus = view.aim;
    view.span = 56.;
    view.zoom = view.span;
    view.tilt = 0.46;
    view.yaw = yaw(&feed.data, site.room) + std::f32::consts::PI - 0.35;
}

/// Observe existing decisions in a fresh island. The capture stops only
/// once the requested activity is in progress.
pub fn observe(seed: u64, moment: &str) -> Feed {
    assert!(
        matches!(
            moment,
            "requested" | "unloading" | "frame" | "open" | "rain"
        ),
        "unknown construction moment: {moment}"
    );
    let mut sim = sim_core::Sim::new(seed, sim_core::ISLAND);
    for minute in (sim_core::CONSTRUCTION_START..21 * 1440).step_by(5) {
        sim.advance(minute);
        let Some(site) = sim.construction_view() else {
            continue;
        };
        let observed = match moment {
            "requested" => site.requester.is_some() && site.stage == BuildStage::Inspect,
            "unloading" => site.unloading.is_some(),
            "frame" => site.stage == BuildStage::Frame && site.worker.is_some(),
            "open" => site.stage == BuildStage::Open,
            "rain" => {
                site.stage == BuildStage::Open
                    && sim.weather().precip
                    && sim.state().data.active_residents().any(|person| {
                        let a = sim.get(person.id);
                        a.room == site.room && a.act == Act::Personal && a.chore_run.is_none()
                    })
            }
            _ => unreachable!(),
        };
        if observed {
            println!("Hall yard {moment} in default island, seed {seed}, minute {minute}");
            return Feed::from_sim(seed, sim, minute);
        }
    }
    panic!("Hall yard {moment} did not occur by day 21 on default island seed {seed}");
}

#[derive(Component)]
pub(crate) enum SiteProp {
    Markers,
    Timber,
    Canvas,
    Posts,
    Frame,
    Roof,
}

impl SiteProp {
    fn visible(&self, site: ConstructionView) -> bool {
        match self {
            Self::Markers => site.stage != BuildStage::Open,
            Self::Timber => site.staged_kg[0] > 0,
            Self::Canvas => site.staged_kg[1] > 0,
            Self::Posts => {
                matches!(site.stage, BuildStage::Finish | BuildStage::Open)
                    || (site.stage == BuildStage::Frame && site.worker.is_some())
            }
            Self::Frame => matches!(site.stage, BuildStage::Finish | BuildStage::Open),
            Self::Roof => site.stage == BuildStage::Open,
        }
    }
}

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    let Some(id) = feed
        .data
        .rooms
        .iter()
        .position(|room| room.key == "reach-hall-yard")
    else {
        return;
    };
    let room = &feed.data.rooms[id];
    let origin = site_center(&feed.data, id);
    let facing = facing(&feed.data, id);
    let half_width = room.width as f32 * 0.29;
    let half_depth = 5.;
    let cube = meshes.add(Cuboid::default());
    let orange = materials.add(color(0xed7c38));
    let pale = materials.add(color(0xffe7ba));
    let timber = materials.add(color(0xa37854));
    let braces = materials.add(color(0x684d36));
    let canvas = materials.add(color(0x537f78));
    let mut block = |part: SiteProp, material: &Handle<StandardMaterial>, at, size, pitch| {
        let visible = feed
            .view
            .construction
            .is_some_and(|site| part.visible(site));
        commands.spawn((
            part,
            Mesh3d(cube.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(origin + facing * at)
                .with_rotation(facing * Quat::from_rotation_x(pitch))
                .with_scale(size),
            if visible {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
        ));
    };
    for x in [-half_width, half_width] {
        for z in [-half_depth, half_depth] {
            for (y, size, material) in [
                (0.31, Vec3::new(1.0, 0.28, 1.0), &orange),
                (0.63, Vec3::new(0.49, 0.36, 0.49), &pale),
                (0.99, Vec3::new(0.34, 0.36, 0.34), &orange),
            ] {
                block(SiteProp::Markers, material, Vec3::new(x, y, z), size, 0.);
            }
            block(
                SiteProp::Posts,
                &timber,
                Vec3::new(x * 0.96, 2.4, z * 0.96),
                Vec3::new(0.42, 4.5, 0.42),
                0.,
            );
        }
    }
    for z in [-half_depth, half_depth] {
        block(
            SiteProp::Frame,
            &braces,
            Vec3::new(0., 4.66, z * 0.96),
            Vec3::new(half_width * 2.1, 0.4, 0.34),
            0.,
        );
    }
    for x in [-half_width * 0.96, 0., half_width * 0.96] {
        for side in [-1., 1.] {
            block(
                SiteProp::Frame,
                &timber,
                Vec3::new(x, 5.27, side * half_depth * 0.5),
                Vec3::new(0.27, 0.29, half_depth * 1.04),
                side * 0.14,
            );
        }
    }
    for (offset, mat) in [(0., &timber), (0.55, &braces), (1.1, &timber)] {
        block(
            SiteProp::Timber,
            mat,
            Vec3::new(-half_width * 0.64, 0.44, -half_depth - 0.7 - offset),
            Vec3::new(6., 0.54, 0.48),
            0.,
        );
    }
    block(
        SiteProp::Canvas,
        &canvas,
        Vec3::new(-half_width * 0.64, 0.51, -half_depth - 3.1),
        Vec3::new(3.4, 0.68, 1.5),
        0.,
    );
    for side in [-1., 1.] {
        block(
            SiteProp::Roof,
            &canvas,
            Vec3::new(0., 5.46, side * half_depth * 0.51),
            Vec3::new(half_width * 2.16, 0.18, half_depth * 1.04),
            side * 0.14,
        );
    }
}

pub fn station(data: &sim_core::Content, site: ConstructionView) -> Option<(Vec3, f64, bool)> {
    let (x, z, toward) = match site.stage {
        BuildStage::Inspect => (10., -5.7, Vec3::Z),
        BuildStage::Stage => (-4.8, -7.5, Vec3::NEG_X),
        BuildStage::Frame => (9.2, -4.6, Vec3::X),
        BuildStage::Finish => (8.9, -4.5, Vec3::X),
        BuildStage::Open => return None,
    };
    let facing = facing(data, site.room);
    let at = center(data, site) + facing * Vec3::new(x, 0., z);
    let toward = facing * toward;
    let heading = f64::from(std::f32::consts::FRAC_PI_2 - toward.x.atan2(toward.z));
    Some((at, heading, false))
}

pub fn visitor(feed: &Feed, i: usize) -> Option<Vec3> {
    let site = feed.view.construction?;
    if site.stage != BuildStage::Open || !feed.view.weather.precip {
        return None;
    }
    let visiting = |a: &crate::bridge::Pose| {
        a.room == site.room
            && a.act == Act::Personal
            && a.chore.is_none()
            && a.potluck_place.is_none()
    };
    let poses = &feed.view.poses;
    if !visiting(&poses[i]) {
        return None;
    }
    let slot = poses[..i].iter().filter(|a| visiting(a)).count();
    let offset = Vec3::new((slot % 8) as f32 * 2.1 - 7.35, 0., (slot / 8) as f32 - 3.5);
    Some(center(&feed.data, site) + facing(&feed.data, site.room) * offset)
}

pub fn show(feed: Res<Feed>, mut props: Query<(&SiteProp, &mut Visibility)>) {
    for (prop, mut visibility) in &mut props {
        visibility.set_if_neq(
            if feed
                .view
                .construction
                .is_some_and(|site| prop.visible(site))
            {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
        );
    }
}

pub fn ui(mut contexts: EguiContexts, feed: Res<Feed>, view: Res<View>) -> Result {
    let Some(site) = feed.view.construction else {
        return Ok(());
    };
    let center = center(&feed.data, site);
    if view.room != Some(site.room) && (view.aim.distance(center) > 40. || view.zoom > 160.) {
        return Ok(());
    }
    let crew = site.crew.map(|i| feed.data.people[i].name.as_str());
    egui::Window::new("Hall yard shelter")
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-18., 78.))
        .resizable(false)
        .collapsible(false)
        .show(contexts.ctx_mut()?, |ui| {
            ui.label(format!("Reach building crew · {} and {}", crew[0], crew[1]));
            if let Some(i) = site.requester {
                ui.label(format!(
                    "{} asked for cover after a wet visit.",
                    feed.data.people[i].name
                ));
            }
            if let Some(i) = site.unloading {
                ui.strong(format!("{} is unloading", feed.data.people[i].name));
            } else if site.missing_kg != [0; 2] {
                ui.strong("Paused for materials");
                for (kg, name) in site.missing_kg.into_iter().zip(["timber", "sailcloth"]) {
                    if kg > 0 {
                        ui.label(format!("Still needs {kg} kg of {name}"));
                    }
                }
            } else {
                ui.strong(site.stage.label());
                if let Some(i) = site.worker {
                    ui.label(format!("{} is working on site", feed.data.people[i].name));
                } else if site.stage != BuildStage::Open {
                    ui.label(format!("{} is assigned", feed.data.people[site.lead].name));
                }
            }
            if site.staged_kg != [0; 2] {
                ui.label(format!(
                    "On site · {} kg timber, {} kg sailcloth",
                    site.staged_kg[0], site.staged_kg[1],
                ));
            } else if site.stage == BuildStage::Open {
                let visitors = feed
                    .view
                    .poses
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| visitor(&feed, *i).is_some())
                    .map(|(i, _)| feed.data.people[i].name.as_str())
                    .collect::<Vec<_>>();
                if visitors.is_empty() {
                    ui.label("The yard is covered for visitors.");
                } else {
                    ui.label(format!("Out of the rain · {}", visitors.join(", ")));
                }
            }
        });
    Ok(())
}
