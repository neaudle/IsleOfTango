// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sun and everything that stands on the island. (What lies
//! loose on it is drawn by `things`.) Buildings are
//! drawn straight from the world's obstacle list, so a wall the rover can
//! bump into is exactly the wall on screen.

use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, Cascades, SimulationLightSystems};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use tango_core::game::sun_height;
use tango_core::noise::smoothstep;
use tango_core::weather::Sky;
use tango_core::world::{Look, Obstacle};

#[derive(Component)]
pub struct Sun;

pub fn srgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}


fn shadow_range(far: bool) -> CascadeShadowConfig {
    let (num_cascades, first_cascade_far_bound, maximum_distance) = if far { (4, 7., 420.) } else { (2, 16., 110.) };
    CascadeShadowConfigBuilder { num_cascades, minimum_distance: 0.3, first_cascade_far_bound, maximum_distance, ..default() }.build()
}

// Bevy builds sun cascades for every active camera. Only the world camera
// sees the sun's layer. Drop the rest before testing every mesh against them.
fn world_shadows(main: Single<Entity, With<crate::MainCam>>, mut sun: Single<&mut Cascades, With<Sun>>) {
    sun.cascades.retain(|view, _| *view == *main);
}

pub fn plugin(app: &mut App) {
    use crate::Stage;
    app.add_systems(Startup, setup)
        .add_systems(PostUpdate, world_shadows
            .after(SimulationLightSystems::UpdateDirectionalLightCascades)
            .before(SimulationLightSystems::UpdateLightFrusta))
        // The light takes its colour from the sky the camera has just been shown.
        .add_systems(Update, light.after(crate::sky::sync).in_set(Stage::Surroundings));
}

pub(crate) fn setup(
    mut commands: Commands,
    world: Res<crate::Island>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.spawn((
        Sun,
        DirectionalLight { illuminance: 9000.0, shadows_enabled: true, ..default() },
        Transform::from_xyz(-400.0, 660.0, 300.0).looking_at(Vec3::ZERO, Vec3::Y),
        shadow_range(false),
    ));
    commands.insert_resource(GlobalAmbientLight { color: srgb(0xf2f1ea), brightness: 520.0, ..default() });

    let mut kit = crate::village::Kit::default();
    // Rock and willow are drawn by the hillside, in `wild`.
    for ob in world.0.obstacles.iter().filter(|o| !matches!(o.look, Look::Rock | Look::Willow | Look::Salmonberry | Look::Spruce | Look::Alder | Look::Span | Look::Trestle)) {
        build(&mut commands, &mut meshes, &mut materials, &mut images, &world.0, &mut kit, ob);
    }
    commands.insert_resource(kit);
}

pub fn paint(materials:&mut Assets<StandardMaterial>, hex: u32, rough: f32) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, ..default() })
}

pub fn part(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, mesh: Mesh, material: Handle<StandardMaterial>, at: Transform) {
    let child = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(material), at)).id();
    commands.entity(root).add_child(child);
}

#[allow(clippy::too_many_arguments)]
fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, world: &tango_core::world::World, kit: &mut crate::village::Kit, ob: &Obstacle) {
    let h = ob.half;
    let root = commands
        .spawn((Transform::from_translation(ob.centre).with_rotation(Quat::from_rotation_y(ob.yaw)), Visibility::Visible))
        .id();
    if crate::roadside::build(commands, meshes, materials, images, world, root, ob) || crate::village::build(commands, meshes, materials, images, world, kit, root, ob) {
        return;
    }
    match ob.look {
        Look::Rock | Look::Willow | Look::Salmonberry | Look::Spruce | Look::Alder | Look::Signpost | Look::Post | Look::FieldBench | Look::Equipment(_) | Look::Bench => {}
        Look::GoalPost => {
            // Driftwood off the beach, a band of whatever paint was going so
            // you know which end it is, and a net float jammed on the top.
            let wood = paint(materials, 0xb3a88f, 0.95);
            let lean = Quat::from_rotation_z(if ob.centre.x.fract() > 0.5 { 0.03 } else { -0.025 });
            part(commands, meshes, root, Mesh::from(Cylinder::new(h.x, h.y * 2.0 + 0.3)), wood, Transform::from_xyz(0.0, -0.15, 0.0).with_rotation(lean));
            let band = paint(materials, if ob.tint == 0 { 0xd8452e } else { 0x2f6fb5 }, 0.7);
            for y in [0.22, 0.42] {
                part(commands, meshes, root, Mesh::from(Cylinder::new(h.x + 0.006, 0.11)), band.clone(), Transform::from_translation(lean * Vec3::Y * (h.y - y)).with_rotation(lean));
            }
            part(commands, meshes, root, Mesh::from(Sphere::new(0.085)), paint(materials, 0xf07a24, 0.55), Transform::from_translation(lean * Vec3::Y * (h.y + 0.04)));
        }
        Look::House | Look::Porch | Look::Depot | Look::Leanto | Look::Tank | Look::StreetLamp | Look::Bollard | Look::Pile | Look::Culvert | Look::Wall | Look::Vault | Look::Furniture | Look::Workbench => {}
        Look::Woodpile => {} // hearth_view
        Look::Lighthouse | Look::Withy => {} // lighthouse
        Look::Span | Look::Trestle => {} // nab_view
        Look::Kerb | Look::Flume => {} // simmer_view
        Look::Hull => {} // boats_view
        Look::Swing => {} // swing_view
        Look::Fling => {} // fling_view
        Look::Drystone => {
            // The model is 1.7 m long and its footing goes down 0.4 m. Turned about, it is another wall.
            let wall = if ob.tint % 2 == 0 { crate::models::model!("drystone-a.glb") } else { crate::models::model!("drystone-b.glb") };
            let turn = Quat::from_rotation_y(if ob.tint % 4 < 2 { 0.0 } else { std::f32::consts::PI });
            let at = Transform::from_xyz(0.0, h.y - 0.79, 0.0).with_rotation(turn).with_scale(Vec3::new(1.0, 1.0, h.z * 2.0 / 1.8));
            commands.spawn((wall, at, Visibility::Inherited, ChildOf(root)));
        }
        Look::Making => {} // makings_view
        Look::Mast => {} // storm_mast
    }
}

pub fn blend(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

pub struct Daylight {
    pub sun_dir: Vec3,
    pub sky: [f32; 3],
    pub horizon: [f32; 3],
    pub sun_colour: [f32; 3],
    pub strength: f32,
    /// How near it is to sunrise or sunset, 0..1.
    pub dusk: f32,
}

pub fn daylight(minute: f32) -> Daylight {
    let h = sun_height(minute);
    let phase = (minute / 1440.0 - 13.0 / 24.0) * std::f32::consts::TAU;
    // The sun swings round through the south.
    let elevation = (h.clamp(-0.3, 1.0) * 0.95).asin().max(0.07);
    let azimuth = phase;
    let sun_dir = Vec3::new(-azimuth.sin() * elevation.cos(), elevation.sin(), elevation.cos() * azimuth.cos()).normalize();
    let day = ((h + 0.05) / 0.3).clamp(0.0, 1.0);
    let dusk = (1.0 - (h / 0.28).abs()).clamp(0.0, 1.0);
    let sky = blend(blend([0.02, 0.03, 0.07], [0.30, 0.52, 0.82], day), [0.42, 0.44, 0.66], dusk * 0.6);
    let horizon = blend(blend([0.05, 0.07, 0.12], [0.74, 0.85, 0.93], day), [0.98, 0.62, 0.40], dusk * 0.75);
    let sun_colour = blend([1.0, 0.97, 0.9], [1.0, 0.58, 0.32], dusk);
    Daylight { sun_dir, sky, horizon, sun_colour, strength: day, dusk }
}

/// The grey a lid of cloud turns the sky at this hour.
fn lid(d: &Daylight) -> [f32; 3] {
    let day = 0.07 + 0.93 * d.strength;
    blend([0.60 * day, 0.64 * day, 0.69 * day], d.horizon, 0.12)
}

/// What distance fades to: the horizon's colour, greyer under cloud and
/// paler in fog.
pub fn haze(d: &Daylight, sky: &Sky) -> [f32; 3] {
    let clear = blend(d.horizon, d.sky, 0.2);
    let grey = lid(d);
    let pale = blend(grey, [grey[0] * 1.22, grey[1] * 1.2, grey[2] * 1.17], 1.0);
    blend(blend(clear, grey, smoothstep(0.5, 0.95, sky.cover)), pale, sky.fog)
}

/// How the camera is travelling. At speed a road moves by half a plate of its
/// tar from one frame to the next, and drawn sharp each time its cracks jump
/// about instead of flowing.
#[derive(Default)]
pub struct Going {
    was: Option<Vec3>,
    /// Over the ground, m/s.
    speed: Vec2,
}

impl Going {
    /// For how long one frame is taken in, s. The same at any frame rate, so
    /// that a slow frame is not a smeared one.
    const SHUTTER: f32 = 1.0 / 120.0;
    /// Nothing drives this fast: the view has cut to somewhere else, m/s.
    const CUT: f32 = 60.0;

    fn slide(&mut self, eye: Vec3, dt: f32) -> Vec2 {
        let went = eye - self.was.replace(eye).unwrap_or(eye);
        let speed = Vec2::new(went.x, went.z) / dt.max(1e-3);
        if speed.length() > Self::CUT {
            self.speed = Vec2::ZERO;
        } else {
            self.speed += (speed - self.speed) * (1.0 - (-dt / 0.06).exp());
        }
        self.speed * Self::SHUTTER
    }
}

#[allow(clippy::too_many_arguments)]
pub fn light(
    play: Res<crate::Play>,
    seen: Res<crate::sky::Seen>,
    mut sun: Single<(&mut DirectionalLight, &mut Transform, &mut CascadeShadowConfig), With<Sun>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    cam: Single<(&mut DistanceFog, &Transform), (With<crate::MainCam>, Without<Sun>)>,
    mut going: Local<Going>,
    mut earths: ResMut<Assets<crate::terrain::Earth>>,
    air: Res<crate::grain::Air>,
    mut clear: ResMut<ClearColor>,
    soil: Res<crate::terrain::Soil>,
) {
    if (sun.2.bounds.len() == 4) != play.menu.far_shadows {
        *sun.2 = shadow_range(play.menu.far_shadows);
    }
    let (mut fog, eye) = cam.into_inner();
    let slide = going.slide(eye.translation, play.fixed_dt.unwrap_or(play.frame_dt));
    let d = daylight(play.game.minute_of_day());
    let sky = seen.0;
    let c = |v: [f32; 3]| Color::srgb(v[0], v[1], v[2]);
    // A lid of cloud takes the sun off the ground and the shadows with it;
    // what is left comes from the whole grey sky at once.
    let shade = smoothstep(0.42, 0.9, sky.cover).max(sky.fog);
    sun.0.illuminance = (1200.0 + 13500.0 * d.strength) * (1.0 - 0.92 * shade);
    sun.0.color = c(blend([0.60, 0.72, 1.0], d.sun_colour, (d.strength * 4.0).min(1.0)));
    *sun.1 = Transform::IDENTITY.looking_to(-d.sun_dir, Vec3::Y);
    ambient.brightness = (410.0 + 990.0 * d.strength) * (1.0 + 0.42 * shade * d.strength - 0.22 * sky.rain);
    ambient.color = c(blend(blend(d.sky, [1.0, 0.98, 0.94], 0.78), [0.86, 0.9, 0.96], shade * 0.7));
    // Distance fades to the horizon colour, bluer the farther you look.
    let haze = haze(&d, &sky);
    fog.color = c(haze);
    fog.directional_light_color = c(d.sun_colour).with_alpha(0.35 * d.strength * (1.0 - shade));
    let far = blend([0.35, 0.5, 0.66], [0.6, 0.62, 0.64], shade);
    fog.falloff = FogFalloff::from_visibility_colors(sky.visibility(), c(far), c(blend([0.8, 0.84, 0.9], haze, shade)));
    clear.0 = c(haze);
    // Wet ground is darker and has a shine on it.
    if let Some(earth) = earths.get_mut(&soil.0) {
        earth.extension.air = *air;
        earth.extension.slide = slide;
        let material = &mut earth.base;
        let k = 1.0 - 0.34 * sky.wet;
        material.base_color = Color::srgb(k, k, k * 1.03);
        material.perceptual_roughness = 0.95 - 0.33 * sky.wet;
        material.reflectance = 0.12 + 0.14 * sky.wet;
    }
}

pub fn fog() -> DistanceFog {
    DistanceFog {
        color: Color::srgb(0.7, 0.8, 0.9),
        directional_light_color: Color::srgba(1.0, 0.95, 0.85, 0.35),
        directional_light_exponent: 18.0,
        falloff: FogFalloff::from_visibility_colors(9000.0, Color::srgb(0.35, 0.5, 0.66), Color::srgb(0.8, 0.84, 0.9)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_road_flows_at_speed_and_is_sharp_when_stopped_or_cut_to() {
        let mut going = Going::default();
        let mut eye = Vec3::ZERO;
        let mut drive = |by: f32, frames: usize| {
            (0..frames).map(|_| { eye.x += by; going.slide(eye, 1.0 / 60.0).length() }).last().unwrap()
        };
        assert_eq!(drive(0.0, 1), 0.0);
        assert!((drive(0.2, 60) - 0.1).abs() < 0.01);
        assert!(drive(0.0, 40) < 0.001);
        drive(0.2, 60);
        assert_eq!(drive(900.0, 1), 0.0);
    }
}
