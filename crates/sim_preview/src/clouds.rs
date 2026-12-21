//! A broken deck and summit caps share one world-space density field that
//! drifts downwind. The kernel air column sets the deck's height and cover,
//! and a coarse height texture lets high ground gather cloud from passing air.
//!
//! One flat quad under the cloud layer gives every pixel a fragment;
//! `clouds.wgsl` walks the view ray through the cloud slab from the real
//! camera position to the scene depth, so panning, turning and zooming look
//! at the same clouds, nothing rides along with the camera, the ray stops at
//! the ground and the field fades out before its edges. `--clouds off|low|high`
//! picks the quality: `low` (the default) is the cheap fallback with fewer
//! steps and no light sample; `off` draws none. `--clouds-report` prints the
//! mean frame time every five seconds so the cost can be compared.
//! Presentation only: nothing here reaches the kernel.
use crate::{Feed, View, bridge::AIR_HEIGHTS, scene::solar_elevation};
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::image::ImageSampler;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, CompareFunction, Extent3d, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    TextureDimension, TextureFormat,
};
use bevy::shader::ShaderRef;

/// Noise period in metres, shared with `clouds.wgsl`: the drift wraps here.
const PERIOD: f64 = 16384.;
/// The field's footprint (x and z, metres): the island and a sea margin.
const FIELD_MIN: Vec2 = Vec2::new(-12000., -12500.);
const FIELD_MAX: Vec2 = Vec2::new(32000., 9500.);
/// How far the cloud drifts per second of island time, per m/s of wind.
const DRIFT_PER_WIND: f64 = 0.35;
/// Optical depth per metre of full-density cloud.
const DENSITY: f32 = 0.009;
/// Highest elevation stored in the normalized height texture.
const HEIGHT_SCALE: f32 = 2040.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Off,
    Low,
    High,
}
impl Quality {
    pub fn from_args(args: &[String]) -> Self {
        let pick = args
            .iter()
            .position(|a| a == "--clouds")
            .and_then(|i| args.get(i + 1));
        match pick.map(String::as_str) {
            Some("off") => Self::Off,
            Some("high") => Self::High,
            _ => Self::Low,
        }
    }
    /// Ray steps, noise octaves and whether each step samples toward the sun.
    fn settings(self) -> (f32, f32, f32) {
        match self {
            Self::Off => (0., 0., 0.),
            Self::Low => (14., 2., 0.),
            Self::High => (30., 3., 1.),
        }
    }
}

/// What the weather makes of the sky.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    /// How much of the island deck is cloud, 0 (none) to 1.
    pub cover: f32,
    /// Cloud base and top, metres above the sea.
    pub base: f32,
    pub top: f32,
    /// Strength of cloud over high ground, 0 to 1.
    pub cap: f32,
}
impl Sky {
    pub const CLEAR: Sky = Sky {
        cover: 0.,
        base: 800.,
        top: 1400.,
        cap: 0.,
    };
    fn shown(&self) -> bool {
        self.cover > 0.01 || self.cap > 0.01
    }
    fn ease(&mut self, to: &Sky, k: f32) {
        self.cover += (to.cover - self.cover) * k;
        self.base += (to.base - self.base) * k;
        self.top += (to.top - self.top) * k;
        self.cap += (to.cap - self.cap) * k;
    }
}

/// The height where the air column first gets humid enough to condense.
fn condensation_height(air: &[sim_core::AirConditions; AIR_HEIGHTS.len()]) -> Option<f32> {
    const CLOUD_HUMIDITY: f32 = 94.;
    let mut previous = air[0].humidity_pct;
    if previous >= CLOUD_HUMIDITY {
        return Some(AIR_HEIGHTS[0]);
    }
    for (i, sample) in air.iter().enumerate().skip(1) {
        if sample.humidity_pct >= CLOUD_HUMIDITY {
            let fraction = (CLOUD_HUMIDITY - previous) / (sample.humidity_pct - previous);
            return Some(AIR_HEIGHTS[i - 1] + fraction * (AIR_HEIGHTS[i] - AIR_HEIGHTS[i - 1]));
        }
        previous = sample.humidity_pct;
    }
    None
}

fn sky(
    w: &sim_core::Weather,
    air: &[sim_core::AirConditions; AIR_HEIGHTS.len()],
    rain: bool,
) -> Sky {
    let wet = rain || w.precip;
    let wind = (w.wind_kmh as f32 / 45.).clamp(0., 1.);
    let visibility = air[0].visibility.metres();
    let mid_slope = air[2]; // 500 m, inside the cap on the two lower summits.
    // Forced rain uses the same visibility distance as rain in the kernel.
    let visibility = if wet {
        visibility.min(4_000)
    } else {
        visibility
    };
    // Snow on the slopes can thicken a rain deck even when the coast sees rain.
    let snow_cover = if mid_slope.visibility == sim_core::Visibility::Poor {
        0.04
    } else {
        0.
    };
    let (visibility_base, cover, depth, cap): (f32, f32, f32, f32) = match visibility {
        0..=300 if !wet => (200., 0.34, 600., 0.65 + 0.35 * wind),
        0..=300 => (200., 0.65 + 0.25 * wind, 1150., 0.75 + 0.25 * wind),
        301..=800 => (280., 0.63 + 0.25 * wind, 1150., 0.7 + 0.3 * wind),
        801..=4_000 => (
            420.,
            0.58 + 0.25 * wind + snow_cover,
            1150.,
            0.65 + 0.35 * wind,
        ),
        _ => {
            let moisture = ((mid_slope.humidity_pct - 88.) / 12.).clamp(0., 1.);
            (900., 0.46 * moisture, 620., 0.5 * moisture)
        }
    };
    let condensation = if rain && !w.precip {
        // The forced rain switch supplies a saturated column.
        0.
    } else if let Some(height) = condensation_height(air) {
        height
    } else {
        return Sky::CLEAR;
    };
    let base = visibility_base.max(condensation);
    Sky {
        cover,
        base,
        top: base + depth,
        cap,
    }
}

/// Where the wind has carried the field by island minute `minute`: an offset
/// in x and z, each wrapped to the noise period so it never loses precision.
pub fn drift_at(minute: f64, downwind: Vec2, wind_kmh: f32) -> Vec2 {
    let metres = minute * 60. * DRIFT_PER_WIND * f64::from(wind_kmh) / 3.6;
    let wrap = |v: f64| (v.rem_euclid(PERIOD)) as f32;
    Vec2::new(
        wrap(metres * f64::from(downwind.x)),
        wrap(metres * f64::from(downwind.y)),
    )
}
/// How far the field moves in `minutes` of island time, unwrapped.
fn carried(minutes: f64, downwind: Vec2, wind_kmh: f32) -> Vec2 {
    downwind * (minutes * 60. * DRIFT_PER_WIND * f64::from(wind_kmh) / 3.6) as f32
}
fn wrapped(v: Vec2) -> Vec2 {
    let p = PERIOD as f32;
    Vec2::new(v.x.rem_euclid(p), v.y.rem_euclid(p))
}
/// A difference of two wrapped offsets, the short way round.
fn signed(v: Vec2) -> Vec2 {
    let p = PERIOD as f32;
    let s = |x: f32| (x + p / 2.).rem_euclid(p) - p / 2.;
    Vec2::new(s(v.x), s(v.y))
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct CloudMaterial {
    // One uniform block; keep the order in sync with `clouds.wgsl`.
    /// Base, top, cover, density per metre.
    #[uniform(0)]
    pub shape: Vec4,
    /// Cap strength, highest terrain sample and height texture scale.
    #[uniform(0)]
    pub cap: Vec4,
    /// Drift offset x, z (wrapped) and the downwind unit vector.
    #[uniform(0)]
    pub drift: Vec4,
    /// Sunlit colour (linear rgb) and ray steps.
    #[uniform(0)]
    pub lit: Vec4,
    /// Shaded underside colour and noise octaves.
    #[uniform(0)]
    pub shade: Vec4,
    /// Direction toward the sun and 1 to sample light toward it.
    #[uniform(0)]
    pub sun: Vec4,
    /// The field's footprint: min x, min z, max x, max z.
    #[uniform(0)]
    pub bounds: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub terrain: Handle<Image>,
}
impl Material for CloudMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://sim_preview/clouds.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    /// Sorted after every other transparent thing, so the sea and smoke
    /// never paint over cloud that hangs in front of them.
    fn depth_bias(&self) -> f32 {
        1.0e7
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // The quad only starts the ray; the shader finds where the cloud is
        // and stops at the scene depth itself.
        descriptor.primitive.cull_mode = None;
        if let Some(depth) = descriptor.depth_stencil.as_mut() {
            depth.depth_compare = CompareFunction::Always;
            depth.depth_write_enabled = false;
        }
        Ok(())
    }
}

pub struct CloudsPlugin;
impl Plugin for CloudsPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "clouds.wgsl");
        app.add_plugins(MaterialPlugin::<CloudMaterial>::default());
    }
}

#[derive(Resource)]
pub struct Clouds {
    material: Handle<CloudMaterial>,
    quality: Quality,
    report: bool,
    highest: f32,
}
#[derive(Component)]
pub struct CloudLayer;

fn height_texture(ground: &sim_core::geography::ground::Ground) -> (Image, f32) {
    const WIDTH: u32 = 256;
    const HEIGHT: u32 = 128;
    let mut pixels = Vec::with_capacity((WIDTH * HEIGHT) as usize);
    for row in 0..HEIGHT {
        for col in 0..WIDTH {
            let uv = Vec2::new(
                (col as f32 + 0.5) / WIDTH as f32,
                (row as f32 + 0.5) / HEIGHT as f32,
            );
            let at = FIELD_MIN + uv * (FIELD_MAX - FIELD_MIN);
            // The coarse cloud field needs only the regional terrain.
            let y = ground.height(f64::from(at.x), f64::from(at.y)) as f32;
            pixels.push((y / HEIGHT_SCALE * 255.).clamp(0., 255.).round() as u8);
        }
    }
    let highest = f32::from(pixels.iter().copied().max().unwrap_or(0)) / 255. * HEIGHT_SCALE;
    let mut image = Image::new(
        Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    (image, highest)
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<CloudMaterial>>,
) {
    let args: Vec<String> = std::env::args().collect();
    let quality = Quality::from_args(&args);
    let (terrain, highest) = if quality == Quality::Off {
        (Handle::default(), 0.)
    } else {
        let (image, highest) = height_texture(&feed.ground.kernel);
        (images.add(image), highest)
    };
    let material = materials.add(CloudMaterial {
        shape: Vec4::ZERO,
        cap: Vec4::ZERO,
        terrain,
        drift: Vec4::ZERO,
        lit: Vec4::ZERO,
        shade: Vec4::ZERO,
        sun: Vec4::Y,
        bounds: Vec4::new(FIELD_MIN.x, FIELD_MIN.y, FIELD_MAX.x, FIELD_MAX.y),
    });
    // Wider than the field so oblique rays through its faded edge still start.
    let margin = 4000.;
    let half = (FIELD_MAX - FIELD_MIN) * 0.5 + margin;
    let middle = (FIELD_MAX + FIELD_MIN) * 0.5;
    commands.spawn((
        Name::new("Cloud layer"),
        CloudLayer,
        Mesh3d(meshes.add(Plane3d::new(Vec3::Y, half))),
        MeshMaterial3d(material.clone()),
        Transform::from_xyz(middle.x, 0., middle.y),
        Visibility::Hidden,
        NotShadowCaster,
        NotShadowReceiver,
    ));
    commands.insert_resource(Clouds {
        material,
        quality,
        report: args.iter().any(|a| a == "--clouds-report"),
        highest,
    });
}

/// What is drawn now, eased toward the weather so a change of hour rolls
/// cloud in or thins it rather than switching it.
#[derive(Default)]
pub struct Shown {
    sky: Option<Sky>,
    /// Where the wind has carried the field, and where it is drawn.
    drift: Option<(Vec2, Vec2)>,
    minute: u64,
    frames: u32,
    seconds: f32,
    since: f32,
}

pub fn drift(
    feed: Res<Feed>,
    view: Res<View>,
    time: Res<Time>,
    clouds: Res<Clouds>,
    mut materials: ResMut<Assets<CloudMaterial>>,
    mut layer: Single<(&mut Transform, &mut Visibility), With<CloudLayer>>,
    mut shown: Local<Shown>,
) {
    let dt = time.delta_secs();
    let f = &feed.view;
    let plain = std::env::args().any(|a| a == "--plain");
    let target = if view.atmosphere && !plain && clouds.quality != Quality::Off {
        sky(&f.weather, &f.air, crate::ambient::raining(f))
    } else {
        Sky::CLEAR
    };
    let now = shown.sky.get_or_insert(target);
    now.ease(&target, 1. - (-0.9 * dt).exp());
    let now = *now;
    if clouds.report {
        shown.frames += 1;
        shown.seconds += dt;
        shown.since += dt;
        if shown.since >= 5. && shown.frames > 0 {
            println!(
                "clouds quality={:?} shown={} cover={:.2} cap={:.2} base={:.0} minute={} humidity={:.0} visibility_m={} frame_ms={:.2}",
                clouds.quality,
                now.shown(),
                now.cover,
                now.cap,
                now.base,
                f.minute,
                f.air[0].humidity_pct,
                f.air[0].visibility.metres(),
                1000. * shown.seconds / shown.frames as f32,
            );
            shown.frames = 0;
            shown.seconds = 0.;
            shown.since = 0.;
        }
    }
    let (tr, vis) = &mut *layer;
    if !now.shown() {
        vis.set_if_neq(Visibility::Hidden);
        return;
    }
    vis.set_if_neq(Visibility::Inherited);
    let wind = crate::water::wind_kmh(&feed);
    let downwind = crate::smoke::drift(&feed).normalize_or(Vec2::X);
    // Carried on with the wind while time runs on; a jump (a skip or a load)
    // starts again from where the clock alone puts it.
    let fresh = drift_at(f.minute as f64, downwind, wind);
    let step = f.minute.saturating_sub(shown.minute) as f64;
    let jumped = f.minute < shown.minute || step > 240.;
    let (target, display) = match shown.drift {
        Some((target, display)) if !jumped => {
            (wrapped(target + carried(step, downwind, wind)), display)
        }
        _ => (fresh, fresh),
    };
    // The clock moves in whole minutes; the drawn field glides between them.
    let gap = signed(target - display);
    let display = if gap.length() > 3000. {
        target
    } else {
        wrapped(display + gap * (1. - (-4. * dt).exp()))
    };
    shown.drift = Some((target, display));
    let at = display;
    shown.minute = f.minute;
    // The slab's floor, as `clouds.wgsl` works it out: the cap's foot.
    tr.translation.y = now.base - 80.;
    let Some(m) = materials.get_mut(&clouds.material) else {
        return;
    };
    let (steps, octaves, light) = clouds.quality.settings();
    let elevation = solar_elevation(f.minute);
    let az = (f.minute % 1440) as f32 / 1440. * std::f32::consts::TAU;
    let toward_sun = Vec3::new(az.sin(), elevation.max(0.025).tan(), -az.cos()).normalize();
    let mood = crate::style::mood(elevation, Some(&f.weather));
    let lin = |c: Color| {
        let c = c.to_linear();
        Vec3::new(c.red, c.green, c.blue)
    };
    let wet = f.weather.precip || crate::ambient::raining(f);
    let sunlit = lin(mood.fill) * 0.3 + lin(mood.sun) * (0.95 * mood.day);
    let sunlit = sunlit.min(Vec3::splat(1.)) * if wet { 0.78 } else { 1. };
    let under = sunlit * if wet { 0.42 } else { 0.6 } + lin(mood.sky) * 0.12;
    m.shape = Vec4::new(now.base, now.top, now.cover, DENSITY);
    m.cap = Vec4::new(now.cap, clouds.highest, HEIGHT_SCALE, 0.);
    m.drift = Vec4::new(at.x, at.y, downwind.x, downwind.y);
    m.lit = sunlit.extend(steps);
    m.shade = under.extend(octaves);
    m.sun = toward_sun.extend(light);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weather(celsius: i32, wind_kmh: u64, fog: bool, precip: bool) -> sim_core::Weather {
        sim_core::Weather {
            celsius,
            wind_kmh,
            fog,
            precip,
        }
    }

    #[test]
    fn visibility_lowers_cloud_onto_the_three_summits() {
        use sim_core::{AirConditions, Visibility};

        let column = |humidity_pct, visibility| {
            [AirConditions {
                humidity_pct,
                visibility,
            }; AIR_HEIGHTS.len()]
        };
        let dry = column(60., Visibility::Clear);
        let rain = column(100., Visibility::Haze);
        let snow = column(100., Visibility::Poor);
        let fog = column(100., Visibility::Fog);
        let clear = sky(&weather(15, 40, false, false), &dry, false);
        assert_eq!(clear, Sky::CLEAR);
        assert!(!clear.shown());

        let wet = sky(&weather(19, 25, false, true), &rain, false);
        assert_eq!(wet, sky(&weather(6, 25, false, true), &rain, false));
        let low = sky(&weather(-3, 25, false, true), &snow, false);
        let fog = sky(&weather(10, 25, true, false), &fog, false);
        assert!(fog.base < low.base && low.base < wet.base);
        assert!(fog.cover < wet.cover && wet.cover < low.cover);
        let mut mountain_snow = rain;
        mountain_snow[2..].fill(snow[0]);
        let mixed = sky(&weather(2, 25, false, true), &mountain_snow, false);
        assert_eq!(mixed.base, wet.base);
        assert!(mixed.cover > wet.cover);

        let mut humid = column(94., Visibility::Clear);
        humid[0].humidity_pct = 75.;
        humid[1].humidity_pct = 85.;
        humid[2].humidity_pct = 90.;
        assert_eq!(condensation_height(&humid), Some(750.));
        let moist = sky(&weather(15, 10, false, false), &humid, false);
        assert!(moist.base > wet.base && moist.cover > clear.cover);

        let calm = sky(&weather(10, 5, false, true), &rain, false);
        let gale = sky(&weather(10, 70, false, true), &rain, false);
        assert!(gale.cap > calm.cap && gale.cover > calm.cover);
        assert!(sky(&weather(10, 20, false, false), &dry, true).shown());

        let sim = sim_core::Sim::new(42, 15);
        let ground = sim_core::geography::ground::Ground::new(42, &sim.state().data);
        let (image, highest) = height_texture(&ground);
        let size = image.texture_descriptor.size;
        let pixels = image.data.as_ref().unwrap();
        for summit in [
            Vec2::new(-3000., -1800.),
            Vec2::new(9500., -2200.),
            Vec2::new(21000., -4600.),
        ] {
            let uv = (summit - FIELD_MIN) / (FIELD_MAX - FIELD_MIN);
            let col = (uv.x * size.width as f32) as usize;
            let row = (uv.y * size.height as f32) as usize;
            let height = f32::from(pixels[row * size.width as usize + col]) / 255. * HEIGHT_SCALE;
            assert!(height > wet.base && height <= highest, "{summit}: {height}");
        }
    }

    #[test]
    fn clouds_drift_downwind_and_wrap_without_losing_place() {
        let east = Vec2::X;
        let a = drift_at(1000., east, 36.);
        let b = drift_at(1001., east, 36.);
        // 10 m/s at 0.35 drift for one minute is 210 m east, none south.
        assert!(((b.x - a.x) - 210.).abs() < 0.5, "{a} {b}");
        assert_eq!(a.y, 0.);
        // A year of island minutes still lands inside one noise period.
        let late = drift_at(525_600. * 3., Vec2::new(-0.6, 0.8), 60.);
        assert!((0.0..PERIOD as f32).contains(&late.x));
        assert!((0.0..PERIOD as f32).contains(&late.y));
        assert_eq!(Quality::from_args(&[]), Quality::Low);
        let args = |s: &str| vec!["--clouds".to_string(), s.to_string()];
        assert_eq!(Quality::from_args(&args("off")), Quality::Off);
        assert_eq!(Quality::from_args(&args("high")), Quality::High);
    }
}
