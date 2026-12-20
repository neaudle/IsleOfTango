//! Geometry and site status read from the authoritative construction project.
use crate::{View, bridge::Feed, scene, style::color};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use sim_core::{BuildStage, ConstructionView};

#[derive(Component)]
pub(crate) enum SiteProp {
    Markers,
    Timber,
    Canvas,
    Frame,
    Roof,
}

impl SiteProp {
    fn visible(&self, site: ConstructionView) -> bool {
        match self {
            Self::Markers => site.stage != BuildStage::Open,
            Self::Timber => site.staged_kg[0] > 0,
            Self::Canvas => site.staged_kg[1] > 0,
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
    let Some(site) = feed.view.construction else {
        return;
    };
    let room = &feed.data.rooms[site.room];
    let origin = scene::center(room);
    let facing = scene::facing(&feed.data, site.room);
    let half_width = room.width as f32 * 0.39;
    let half_depth = room.depth as f32 * 0.37;
    let cube = meshes.add(Cuboid::default());
    let orange = materials.add(color(0xed7c38));
    let pale = materials.add(color(0xffe7ba));
    let timber = materials.add(color(0xa37854));
    let braces = materials.add(color(0x684d36));
    let canvas = materials.add(color(0x537f78));
    let mut block = |part: SiteProp, material: &Handle<StandardMaterial>, at, size, pitch| {
        let visible = part.visible(site);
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
                SiteProp::Frame,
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
            Vec3::new(-half_width * 0.64, 0.44, half_depth * 0.5 + offset),
            Vec3::new(6., 0.54, 0.48),
            0.,
        );
    }
    block(
        SiteProp::Canvas,
        &canvas,
        Vec3::new(-half_width * 0.64, 0.51, half_depth * 0.5 - 1.4),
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
    let room = &data.rooms[site.room];
    let (x, z, toward) = match site.stage {
        BuildStage::Inspect => (0.36, 0.34, Vec3::X),
        BuildStage::Stage | BuildStage::Frame => (-0.20, 0.29, Vec3::NEG_Z),
        BuildStage::Finish => (-0.37, -0.28, Vec3::NEG_Z),
        BuildStage::Open => return None,
    };
    let facing = scene::facing(data, site.room);
    let at =
        scene::center(room) + facing * Vec3::new(x * room.width as f32, 0., z * room.depth as f32);
    let toward = facing * toward;
    let heading = f64::from(std::f32::consts::FRAC_PI_2 - toward.x.atan2(toward.z));
    Some((at, heading, false))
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
    let center = scene::center(&feed.data.rooms[site.room]);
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
            if site.missing_kg != [0; 2] {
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
                ui.label("The yard is covered for visitors.");
            }
        });
    Ok(())
}
