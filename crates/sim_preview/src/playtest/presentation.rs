//! Windowless presentation for the isolated playtest mailbox.
//!
//! The mailbox normally drives an ordinary Preview window. With `--windowless`
//! appended to the mailbox launch, the same app runs with no window and no
//! Winit event loop: a paced schedule loop (Bevy's headless renderer pattern)
//! ticks the world, the ordinary main camera and its primary egui context draw
//! into one fixed image, and screenshots read that image. Everything else
//! (world, camera controls, UI, mailbox actions and replies) is the same code
//! as the windowed session, so a locked but awake Mac can still be playtested.
//!
//! What must stay true:
//! - Desktop Preview never sees any of this; the mailbox and exact capture launches can opt in.
//! - The opening observation is held until the world and UI have actually drawn
//!   (cold shader compilation can take minutes), and that wait has its own
//!   deadline, separate from the short per-action capture deadline.

use crate::pip;
use bevy::{
    asset::{RecursiveDependencyLoadState, uuid_handle},
    camera::{ImageRenderTarget, RenderTarget},
    prelude::*,
    render::{
        render_resource::{TextureFormat, TextureUsages},
        view::screenshot::Screenshot,
    },
};

/// Appended after `--isolated-playtester-v1 MAILBOX BUILD_SHA`.
pub const FLAG: &str = "--windowless";

/// Logical viewport of a mailbox session, in both modes. The windowed session
/// opens a window of this size; the windowless one renders an image of it.
pub const VIEWPORT: (u32, u32) = (1440, 900);

/// Pixels per logical point in the windowless image. A windowed session uses
/// whatever the display offers (2 on a Retina panel), so the two are compared
/// by logical viewport, seed, minute and camera, never byte for byte.
pub const SCALE: f32 = 1.;

/// Longest the first observation may wait for world and UI to draw. A cold
/// shader cache on a debug build is the slow case.
pub const COLD_START_SECS: f64 = 900.;

/// Longest one action's captures may take to reach the mailbox once the
/// action's reply is ready, by mode.
pub const WINDOW_CAPTURE_SECS: f64 = 2.;
pub const WINDOWLESS_CAPTURE_SECS: f64 = 10.;

/// Frames in a row on which everything must look ready before the opening
/// observation is released, so late scene spawns and the first UI layout land.
const STEADY_FRAMES: u32 = 30;

/// The image the windowless main camera, picture-in-picture camera and egui
/// draw into. A fixed handle lets cameras spawned in `Startup` name it before
/// `install` has inserted the image.
pub const OUTPUT: Handle<Image> = uuid_handle!("4f6c2a7e-31d8-4b0a-9d55-8a3e7c1f2b64");

/// Present only in a windowless session.
#[derive(Resource, Default)]
pub struct Windowless {
    /// Real time at which world and UI were first steadily ready.
    pub ready: Option<f64>,
    /// What the opening is still waiting for, for a cold-start failure.
    pub waiting: &'static str,
    steady: u32,
}

impl Windowless {
    /// Seconds of cold startup left before the session must fail, or `None`
    /// once ready.
    pub fn startup_overdue(&self, now: f64) -> Option<String> {
        (self.ready.is_none() && now > COLD_START_SECS).then(|| {
            format!(
                "Windowless Preview was not ready after {COLD_START_SECS:.0} s of cold startup (still waiting for {}).",
                self.waiting
            )
        })
    }
}

/// The render target for a Preview camera: the window normally, the fixed
/// image in a windowless session.
pub fn camera_target(windowless: bool) -> RenderTarget {
    if windowless {
        RenderTarget::Image(ImageRenderTarget {
            handle: OUTPUT,
            scale_factor: SCALE,
        })
    } else {
        RenderTarget::default()
    }
}

pub fn screenshot(windowless: bool) -> Screenshot {
    Screenshot(camera_target(windowless))
}

/// Physical pixel size of the windowless image.
pub fn physical() -> (u32, u32) {
    (
        (VIEWPORT.0 as f32 * SCALE) as u32,
        (VIEWPORT.1 as f32 * SCALE) as u32,
    )
}

fn target_image((w, h): (u32, u32)) -> Image {
    let mut image = Image::new_target_texture(w, h, TextureFormat::bevy_default(), None);
    // Screenshots copy out of this texture.
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    image
}

/// Call after the default plugins are added.
pub fn install(app: &mut App, size: (u32, u32)) {
    app.world_mut()
        .resource_mut::<Assets<Image>>()
        .insert(OUTPUT.id(), target_image(size))
        .expect("the windowless target image could not be stored");
    app.init_resource::<Windowless>()
        .add_systems(Last, watch_ready);
}

/// What the world and UI still need before the opening may be captured.
pub fn pending(
    size: (u32, u32),
    gpu: bool,
    main_size: Option<UVec2>,
    scenes_loading: usize,
    ui_drawn: bool,
) -> Option<&'static str> {
    let (w, h) = size;
    if !gpu {
        Some("a GPU adapter")
    } else if main_size != Some(UVec2::new(w, h)) {
        Some("the main camera's image target")
    } else if scenes_loading > 0 {
        Some("island models to load")
    } else if !ui_drawn {
        Some("the first UI frame")
    } else {
        None
    }
}

fn watch_ready(
    mut state: ResMut<Windowless>,
    real: Res<Time<Real>>,
    server: Res<AssetServer>,
    // A model given up on (broken or stuck) shows a placeholder instead and
    // must not hold the opening back.
    scenes: Query<&SceneRoot, Without<crate::asset_watch::GaveUp>>,
    ui: Query<&bevy_egui::EguiRenderOutput, With<bevy_egui::PrimaryEguiContext>>,
    main: Query<&Camera, With<pip::MainCam>>,
    viewport: Res<crate::Windowless>,
    game_only: Option<Res<crate::free_camera::GameOnly>>,
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
) {
    if state.ready.is_some() {
        return;
    }
    let loading = scenes
        .iter()
        .filter(|scene| {
            matches!(
                server.get_recursive_dependency_load_state(&scene.0),
                Some(
                    RecursiveDependencyLoadState::NotLoaded | RecursiveDependencyLoadState::Loading
                )
            )
        })
        .count();
    let waiting = pending(
        viewport.0.expect("windowless viewport"),
        adapter.is_some(),
        main.single().ok().and_then(Camera::physical_target_size),
        loading,
        game_only.is_some() || ui.iter().any(|out| !out.paint_jobs.is_empty()),
    );
    match waiting {
        Some(what) => {
            state.waiting = what;
            state.steady = 0;
        }
        None => {
            state.steady += 1;
            if state.steady >= STEADY_FRAMES {
                state.ready = Some(real.elapsed_secs_f64());
            }
        }
    }
}

/// Why a captured frame cannot stand for what the session asked to see, if it
/// cannot: wrong size (an incomplete target) or a single flat colour (a frame
/// that never drew, or drew only the clear colour).
pub fn frame_fault(image: &::image::RgbImage, expected: Option<(u32, u32)>) -> Option<String> {
    let (w, h) = image.dimensions();
    if let Some(expected) = expected
        && expected != (w, h)
    {
        return Some(format!(
            "Preview drew a {w}x{h} frame instead of {}x{}.",
            expected.0, expected.1
        ));
    }
    if w == 0 || h == 0 {
        return Some("Preview drew an empty frame.".into());
    }
    let (mut low, mut high) = ([u8::MAX; 3], [0u8; 3]);
    for pixel in image.pixels().step_by(97) {
        for c in 0..3 {
            low[c] = low[c].min(pixel[c]);
            high[c] = high[c].max(pixel[c]);
        }
    }
    (0..3)
        .all(|c| high[c].saturating_sub(low[c]) < 6)
        .then(|| "Preview drew a blank frame.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windowless_frames_must_be_full_size_and_drawn() {
        let size = physical();
        let blank = ::image::RgbImage::from_pixel(size.0, size.1, ::image::Rgb([111, 180, 220]));
        assert!(frame_fault(&blank, Some(size)).unwrap().contains("blank"));
        let mut drawn = blank.clone();
        for (x, y, pixel) in drawn.enumerate_pixels_mut() {
            if (x / 40 + y / 40) % 2 == 0 {
                *pixel = ::image::Rgb([40, 90, 30]);
            }
        }
        assert_eq!(frame_fault(&drawn, Some(size)), None);
        // The windowed session's size comes from the display, so it is not fixed.
        assert_eq!(frame_fault(&drawn, None), None);
        let small = ::image::RgbImage::from_pixel(640, 480, ::image::Rgb([0, 0, 0]));
        assert!(frame_fault(&small, Some(size)).unwrap().contains("640x480"));
    }

    #[test]
    fn windowless_opening_waits_for_gpu_target_models_and_ui_in_order() {
        let size = UVec2::new(physical().0, physical().1);
        assert_eq!(
            pending(physical(), false, None, 0, false),
            Some("a GPU adapter")
        );
        assert_eq!(
            pending(physical(), true, Some(UVec2::new(1, 1)), 0, true),
            Some("the main camera's image target")
        );
        assert_eq!(
            pending(physical(), true, Some(size), 3, true),
            Some("island models to load")
        );
        assert_eq!(
            pending(physical(), true, Some(size), 0, false),
            Some("the first UI frame")
        );
        assert_eq!(pending(physical(), true, Some(size), 0, true), None);
        let mut state = Windowless {
            waiting: "the first UI frame",
            ..default()
        };
        assert_eq!(state.startup_overdue(COLD_START_SECS - 1.), None);
        assert!(
            state
                .startup_overdue(COLD_START_SECS + 1.)
                .unwrap()
                .contains("cold startup (still waiting for the first UI frame)")
        );
        state.ready = Some(5.);
        assert_eq!(state.startup_overdue(COLD_START_SECS + 1.), None);
        // Cold startup is minutes; one action's captures are seconds.
        assert!(WINDOWLESS_CAPTURE_SECS * 10. < COLD_START_SECS);
    }
}
