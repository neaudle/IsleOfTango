//! The clock bodies move on.
//!
//! The island's own clock runs at whatever speed the viewer has chosen: a
//! minute of it lasts a minute in real time behind the wheel of the bot,
//! six seconds while stories play and next to nothing at Max. A hammer
//! blow, a stirred pot or a hand marking the words of a sentence takes
//! about a second whichever of those it is, the way a film of a slow
//! afternoon still shows people moving like people. So everything that
//! repeats in a body (strokes of work, talking hands, a shift of weight)
//! reads this clock instead: real seconds, stopped while the island is
//! paused.
//!
//! Anything that has to land on an island minute (a walk that ends when
//! the visit begins, a throw that leaves the hand when the game says so)
//! stays on the island's clock.
use crate::bridge::Feed;
use bevy::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering};

static SECONDS: AtomicU64 = AtomicU64::new(0);

/// Real seconds bodies have been moving for.
pub(crate) fn seconds() -> f64 {
    f64::from_bits(SECONDS.load(Ordering::Relaxed))
}

/// The same, for the many places that work in single precision. Wrapped
/// well inside what a `f32` can still tell apart from frame to frame.
pub(crate) fn beat() -> f32 {
    (seconds() % 4096.) as f32
}

#[derive(Default)]
pub(crate) struct Run {
    last: Option<f64>,
}

/// Advance with real time while the island runs, or when a paused step
/// moves it. The first reading starts from the island's own minute, so two
/// stills of different minutes do not catch everyone in the same pose.
pub(crate) fn tick(time: Res<Time>, feed: Res<Feed>, mut run: Local<Run>) {
    let visual = feed.view.visual_time();
    let now = match run.last {
        None => visual * 7.3,
        Some(last) if feed.view.speed != 0 || visual != last => seconds() + f64::from(time.delta_secs().min(0.1)),
        Some(_) => seconds(),
    };
    run.last = Some(visual);
    SECONDS.store(now.to_bits(), Ordering::Relaxed);
}
