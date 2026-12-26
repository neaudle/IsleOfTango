//! A broken deck and summit caps share one world-space density field that
//! drifts downwind. The kernel air column sets the deck's height and cover,
//! and a coarse height texture lets high ground gather cloud from passing air.
//!
//! A screen-covering mesh gives every pixel of every camera a fragment;
//! `clouds.wgsl` walks the view ray through the cloud slab from the real
//! camera position to the scene depth, so panning, turning and zooming look
//! at the same clouds from under, inside or over them, nothing rides along
//! with the camera, the ray stops at the ground and the field fades out
//! before its edges. Seen from over its base the cloud is only a veil on
//! ground and sea, so weather never hides what is being watched. The drawn
//! drift is held to a calm pace however fast island time runs. Behind
//! everything `sky.wgsl` grades the sky from the horizon colour to a deeper
//! zenith and gives the sun its glow. `--clouds off|low|high`
//! picks the quality: `low` (the default) is the cheap fallback with fewer
//! steps and one light sample; `off` draws none. `--clouds-report` prints the
//! mean frame time every five seconds so the cost can be compared.
//! Presentation only: nothing here reaches the kernel.
use crate::{Feed, View, scene::solar_elevation};
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, CompareFunction, Extent3d, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    TextureDimension, TextureFormat,
};
use bevy::shader::ShaderRef;
use sim_core::{AIR_HEIGHTS, cloud_base};

/// Noise period in metres, shared with `clouds.wgsl`: the drift wraps here.
const PERIOD: f64 = 16384.;
/// The field's footprint (x and z, metres): the island and a sea margin.
const FIELD_MIN: Vec2 = Vec2::new(-12000., -12500.);
const FIELD_MAX: Vec2 = Vec2::new(32000., 9500.);
/// How far the cloud drifts per second of island time, per m/s of wind.
const DRIFT_PER_WIND: f64 = 0.35;
/// The fastest the drawn field moves, metres per real second: at high time
/// rates the wind would otherwise fling it across the island every frame.
const DRIFT_PACE: f32 = 70.;
/// Drift still owed to the clock beyond this is forgotten, not caught up.
const DRIFT_OWED: f32 = 500.;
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
    /// Ray steps, noise octaves and number of samples toward the sun.
    fn settings(self) -> (f32, f32, f32) {
        match self {
            Self::Off => (0., 0., 0.),
            Self::Low => (60., 4., 1.),
            Self::High => (96., 5., 2.),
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
    let (cover, depth, cap): (f32, f32, f32) = match visibility {
        0..=300 if !wet => (0.34, 600., 0.65 + 0.35 * wind),
        0..=300 => (0.65 + 0.25 * wind, 1150., 0.75 + 0.25 * wind),
        301..=800 => (0.63 + 0.25 * wind, 1150., 0.7 + 0.3 * wind),
        801..=4_000 => (0.58 + 0.25 * wind + snow_cover, 1150., 0.65 + 0.35 * wind),
        _ => {
            let moisture = ((mid_slope.humidity_pct - 88.) / 12.).clamp(0., 1.);
            (0.46 * moisture, 620., 0.5 * moisture)
        }
    };
    let Some(base) = cloud_base(air, wet, rain && !w.precip) else {
        return Sky::CLEAR;
    };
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
/// One frame of the drawn drift: `display` moves toward the `owed` distance
/// the clock has put ahead of it, smoothly between whole island minutes and
/// never faster than `DRIFT_PACE`. Returns the new place and what is still
/// owed; a debt too long to glide through is dropped.
fn glide(display: Vec2, owed: Vec2, dt: f32) -> (Vec2, Vec2) {
    let owed = owed.clamp_length_max(DRIFT_OWED);
    let step = (owed * (1. - (-4. * dt).exp())).clamp_length_max(DRIFT_PACE * dt);
    (wrapped(display + step), owed - step)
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
    /// Direction toward the sun and light sample count.
    #[uniform(0)]
    pub sun: Vec4,
    /// The field's footprint: min x, min z, max x, max z.
    #[uniform(0)]
    pub bounds: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub terrain: Handle<Image>,
    #[texture(3, dimension = "3d")]
    #[sampler(4)]
    pub lattice: Handle<Image>,
}
impl Material for CloudMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://sim_preview/clouds.wgsl".into()
    }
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
        // The mesh only starts the ray; the shader finds where the cloud is
        // and stops at the scene depth itself.
        descriptor.primitive.cull_mode = None;
        if let Some(depth) = descriptor.depth_stencil.as_mut() {
            depth.depth_compare = CompareFunction::Always;
            depth.depth_write_enabled = false;
        }
        Ok(())
    }
}

/// The graded sky behind the island: see `sky.wgsl`.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct SkyMaterial {
    // One uniform block; keep the order in sync with `sky.wgsl`.
    #[uniform(0)]
    pub horizon: Vec4,
    #[uniform(0)]
    pub zenith: Vec4,
    /// Direction toward the sun and the glow's strength.
    #[uniform(0)]
    pub sun: Vec4,
    #[uniform(0)]
    pub glow: Vec4,
}
impl Material for SkyMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://sim_preview/sky.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://sim_preview/sky.wgsl".into()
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
        // Drawn at the far plane, only where nothing else was.
        descriptor.primitive.cull_mode = None;
        if let Some(depth) = descriptor.depth_stencil.as_mut() {
            depth.depth_compare = CompareFunction::GreaterEqual;
            depth.depth_write_enabled = false;
        }
        Ok(())
    }
}

pub struct CloudsPlugin;
impl Plugin for CloudsPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "clouds.wgsl");
        embedded_asset!(app, "sky.wgsl");
        app.add_plugins(MaterialPlugin::<CloudMaterial>::default());
        app.add_plugins(MaterialPlugin::<SkyMaterial>::default());
    }
}

#[derive(Resource)]
pub struct Clouds {
    material: Handle<CloudMaterial>,
    sky: Handle<SkyMaterial>,
    quality: Quality,
    report: bool,
    highest: f32,
}
#[derive(Component)]
pub struct CloudLayer;
#[derive(Component)]
pub struct SkyBackdrop;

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

/// A 4 KiB lattice shared by all octaves. Hardware trilinear filtering
/// interpolates eight neighbouring values, including across the wind wrap.
fn cloud_lattice() -> Image {
    const SIDE: u32 = 16;
    let mut seed = 0x12a6_b53d_u32;
    let bytes = (0..SIDE.pow(3))
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed >> 24) as u8
        })
        .collect();
    let mut image = Image::new(
        Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: SIDE },
        TextureDimension::D3,
        bytes,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<CloudMaterial>>,
    mut skies: ResMut<Assets<SkyMaterial>>,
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
        lattice: images.add(cloud_lattice()),
        drift: Vec4::ZERO,
        lit: Vec4::ZERO,
        shade: Vec4::ZERO,
        sun: Vec4::Y,
        bounds: Vec4::new(FIELD_MIN.x, FIELD_MIN.y, FIELD_MAX.x, FIELD_MAX.y),
    });
    // Both shaders place this mesh over the whole screen themselves.
    let screen = meshes.add(Rectangle::new(2., 2.));
    commands.spawn((
        Name::new("Cloud layer"),
        CloudLayer,
        Mesh3d(screen.clone()),
        MeshMaterial3d(material.clone()),
        Transform::IDENTITY,
        Visibility::Hidden,
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
    ));
    let sky = skies.add(SkyMaterial {
        horizon: Vec4::ZERO,
        zenith: Vec4::ZERO,
        sun: Vec4::Y,
        glow: Vec4::ZERO,
    });
    commands.spawn((
        Name::new("Sky"),
        SkyBackdrop,
        Mesh3d(screen),
        MeshMaterial3d(sky.clone()),
        Transform::IDENTITY,
        Visibility::Hidden,
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
    ));
    commands.insert_resource(Clouds {
        material,
        sky,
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
    /// Where the field is drawn, and the drift the clock still owes it.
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
    mut skies: ResMut<Assets<SkyMaterial>>,
    mut layer: Single<&mut Visibility, With<CloudLayer>>,
    mut backdrop: Single<&mut Visibility, (With<SkyBackdrop>, Without<CloudLayer>)>,
    mut shown: Local<Shown>,
) {
    let dt = time.delta_secs();
    let f = &feed.view;
    let plain = std::env::args().any(|a| a == "--plain");
    // The island map is a chart: it is read without weather over it.
    let target = if view.atmosphere && !view.atlas && !plain && clouds.quality != Quality::Off {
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
    let elevation = solar_elevation(f.minute);
    let mood = crate::style::mood(elevation, Some(&f.weather));
    let toward_sun = crate::scene::lamp_direction(f.minute, elevation, mood.moon);
    let lin = |c: Color| {
        let c = c.to_linear();
        Vec3::new(c.red, c.green, c.blue)
    };
    // The sky follows the same lighting inputs as the clear colour it meets
    // at the horizon; the chart and the plain views keep their flat ground.
    let graded = view.atmosphere && !view.atlas && !plain;
    backdrop.set_if_neq(if graded {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if graded && let Some(s) = skies.get_mut(&clouds.sky) {
        let (minute, weather) = crate::scene::lighting_inputs(&feed, &view);
        let mood = crate::style::mood(solar_elevation(minute), weather);
        let horizon = lin(mood.sky);
        let clear = mood.sun_lux / (mood.day * crate::style::CLEAR_SUN_LUX).max(1.);
        s.horizon = horizon.extend(1.);
        s.zenith = (horizon * Vec3::new(0.42, 0.55, 0.8)).extend(1.);
        s.sun = toward_sun.extend(mood.day * clear.clamp(0., 1.).powi(2) + 0.16 * mood.moon);
        s.glow = lin(mood.sun).extend(mood.moon);
    }
    let vis = &mut *layer;
    if !graded || !now.shown() {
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
    let (display, owed) = match shown.drift {
        Some((display, owed)) if !jumped => {
            glide(display, owed + carried(step, downwind, wind), dt)
        }
        _ => (fresh, Vec2::ZERO),
    };
    shown.drift = Some((display, owed));
    let at = display;
    shown.minute = f.minute;
    let Some(m) = materials.get_mut(&clouds.material) else {
        return;
    };
    let (steps, octaves, light) = clouds.quality.settings();
    let wet = f.weather.precip || crate::ambient::raining(f);
    // Cloud has no light of its own: what the sky and the key lamp give it
    // falls with them, so a night cloud is a dark shape, not a grey one.
    let sky_share = (mood.fill_brightness / crate::style::DAY_FILL).min(1.);
    let sunlit = lin(mood.fill) * (0.3 * sky_share)
        + lin(mood.sun) * (0.95 * mood.sun_lux / crate::style::CLEAR_SUN_LUX);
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

    #[test]
    fn the_drawn_drift_keeps_a_calm_pace_at_any_time_rate() {
        // A thousand-fold clock in a gale: forty island minutes every frame.
        let downwind = Vec2::X;
        let (mut at, mut owed) = (Vec2::ZERO, Vec2::ZERO);
        let dt = 1. / 60.;
        for _ in 0..600 {
            let before = at;
            (at, owed) = glide(at, owed + carried(40., downwind, 70.), dt);
            let moved = (at - before).length();
            assert!(moved <= DRIFT_PACE * dt + 1e-3, "moved {moved} m in a frame");
            assert!(owed.length() <= DRIFT_OWED);
        }
        assert!(at.x > 0.5 * DRIFT_PACE * 10., "the field still drifts downwind");
    }

    #[test]
    fn at_an_ordinary_pace_the_drift_follows_the_clock() {
        // One island minute a second in a light breeze.
        let downwind = Vec2::new(0., 1.);
        let (mut at, mut owed) = (Vec2::ZERO, Vec2::ZERO);
        let dt = 1. / 60.;
        for frame in 0..600 {
            let step = if frame % 60 == 0 { 1. } else { 0. };
            (at, owed) = glide(at, owed + carried(step, downwind, 10.), dt);
        }
        let due = carried(10., downwind, 10.).y;
        assert!((at.y - due).abs() < 0.1 * due, "drawn {} of {due} m", at.y);
    }
}
