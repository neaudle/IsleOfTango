//! `--frame-bench`: a repeatable frame-time benchmark for a release Preview.
//!
//! It opens the ordinary app (pipelined rendering on, the window's normal
//! VSync unless `--frame-bench-no-vsync`), warms each camera view while
//! paused, then holds a fixed camera at each speed and records:
//!
//! - frame intervals (start of one frame to the next), with p50/p95/p99 and
//!   counts over 33 ms and 100 ms;
//! - main-thread work per frame (`First` to `Last`), and the rest of the
//!   interval, which is time spent waiting on the render thread and present;
//! - `Feed::refresh`, the main-thread snapshot handoff;
//! - on the simulation thread: each `Sim::advance`, each snapshot build, and
//!   the share of wall time the thread was busy rather than sleeping;
//! - simulated minutes per real second, mesh and entity counts.
//!
//! GPU time is not measured: Bevy 0.18's render diagnostics record CPU spans
//! on Metal. The report says so instead of guessing.
//!
//! The default is a small smoke run (harbour at paused, 20x and Max). Add
//! `--frame-bench-matrix` for every view; Validation owns that longer run.
//! `--frame-bench-roster village|island|N` picks the population on the same
//! executable so rosters can be compared row for row.

use crate::{
    View,
    bridge::{Cmd, Feed},
    observer,
    scene::center,
};
use bevy::{prelude::*, window::PrimaryWindow};
use std::{
    sync::{OnceLock, atomic::Ordering},
    time::Instant,
};

static LAUNCH: OnceLock<Instant> = OnceLock::new();
static FEED_READY: OnceLock<f64> = OnceLock::new();

/// Call first thing in `main`, so start-up is timed from process launch.
pub fn mark_launch() {
    LAUNCH.get_or_init(Instant::now);
}
/// Call once the world has been simulated to its opening minute.
pub fn mark_feed_ready() {
    FEED_READY.get_or_init(since_launch);
}
fn since_launch() -> f64 {
    LAUNCH.get_or_init(Instant::now).elapsed().as_secs_f64()
}

pub fn requested(args: &[String]) -> bool {
    args.iter().any(|a| a == "--frame-bench")
}

/// The roster the benchmark asks for, if any: `village`, `island` or a count.
pub fn roster(args: &[String]) -> Option<usize> {
    if !requested(args) {
        return None;
    }
    let at = args.iter().position(|a| a == "--frame-bench-roster")?;
    match args.get(at + 1).map(String::as_str) {
        Some("village") => Some(sim_core::VILLAGE),
        Some("island") => Some(sim_core::ISLAND),
        Some(n) => n.parse().ok().filter(|&n| n > 0),
        None => None,
    }
}

pub fn present_mode(args: &[String]) -> bevy::window::PresentMode {
    if requested(args) && args.iter().any(|a| a == "--frame-bench-no-vsync") {
        bevy::window::PresentMode::AutoNoVsync
    } else {
        Window::default().present_mode
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shot {
    Harbor,
    Interior,
    Island,
    FollowNews,
    NewsLog,
    NewsMain,
    NewsPip,
}
impl Shot {
    fn name(self) -> &'static str {
        match self {
            Shot::Harbor => "harbor",
            Shot::Interior => "crowded-interior",
            Shot::Island => "whole-island",
            Shot::FollowNews => "follow-news",
            Shot::NewsLog => "news-log",
            Shot::NewsMain => "news-main",
            Shot::NewsPip => "news-pip",
        }
    }
    /// Puts the camera on a fixed pose for this view. Follow+News hands the
    /// camera to the news director, as an observer would.
    fn apply(self, v: &mut View, watch: &mut observer::Watch, feed: &Feed, now: f64) -> bool {
        *v = View {
            quiet_ui: v.quiet_ui,
            #[cfg(target_os = "macos")]
            ambience: v.ambience,
            #[cfg(target_os = "macos")]
            ambience_gain: v.ambience_gain,
            ..default()
        };
        watch.news = false;
        watch.auto = false;
        watch.broadcast_pip = false;
        let mut ready = true;
        match self {
            Shot::Harbor => v.harbor(),
            Shot::Island => v.island(),
            Shot::Interior => {
                // The crowded Reach cafe, framed as `--movement-crowd cafe`.
                if let Some(room) = feed.data.rooms.iter().position(|r| r.key == "reach-cafe") {
                    v.aim = center(&feed.data.rooms[room]);
                    v.zoom = 22.;
                    v.yaw = feed.data.yaw(room) as f32 + 0.5;
                    v.room = Some(room);
                    v.inspect = true;
                    v.cut = true;
                }
            }
            Shot::FollowNews => {
                watch.news = true;
                watch.auto = true;
                v.options[8] = false;
            }
            Shot::NewsLog | Shot::NewsMain | Shot::NewsPip => {
                v.options[8] = false;
                ready = watch.frame_bench_news(
                    now,
                    feed,
                    v,
                    matches!(self, Shot::NewsMain),
                    matches!(self, Shot::NewsPip),
                );
            }
        }
        v.focus = v.aim;
        v.span = v.zoom;
        ready
    }
}

fn speed_name(speed: u32) -> String {
    match speed {
        0 => "paused".into(),
        u32::MAX => "max".into(),
        n => format!("{n}x"),
    }
}

#[derive(Clone, Copy)]
struct Section {
    shot: Shot,
    speed: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Warm(usize),
    Settle(usize),
    Measure(usize),
    /// Write the report and quit, once.
    Done,
    Finished,
}

#[derive(Default, Clone, Copy)]
struct Sample {
    interval: f32,
    main: f32,
    refresh: f32,
    handoff: bool,
}

#[derive(Resource)]
pub struct FrameBench {
    plan: Vec<Section>,
    warm_shots: Vec<Shot>,
    warm_secs: f32,
    settle_secs: f32,
    measure_secs: f32,
    phase: Phase,
    phase_start: Instant,
    rate_sent: bool,
    frame_start: Option<Instant>,
    prev_main: f32,
    first_frame: Option<f64>,
    samples: Vec<Sample>,
    start_minute: f64,
    rows: Vec<serde_json::Value>,
    roster: usize,
    meta: serde_json::Value,
}

impl FrameBench {
    pub fn new(args: &[String], roster: usize) -> Self {
        let matrix = args.iter().any(|a| a == "--frame-bench-matrix");
        let news = args.iter().any(|a| a == "--frame-bench-news");
        let shots: Vec<Shot> = if news {
            vec![Shot::NewsLog, Shot::NewsMain, Shot::NewsPip]
        } else if matrix {
            vec![Shot::Harbor, Shot::Interior, Shot::Island, Shot::FollowNews]
        } else {
            vec![Shot::Harbor]
        };
        let speeds: &[u32] = if news { &[0] } else { &[0, 20, u32::MAX] };
        let plan = shots
            .iter()
            .flat_map(|&shot| speeds.iter().map(move |&speed| Section { shot, speed }))
            .collect();
        Self {
            plan,
            warm_secs: if matrix { 4. } else { 6. },
            settle_secs: if matrix && !news { 3. } else { 2. },
            measure_secs: if news {
                5.
            } else if matrix {
                10.
            } else {
                6.
            },
            warm_shots: shots,
            phase: Phase::Warm(0),
            phase_start: Instant::now(),
            rate_sent: false,
            frame_start: None,
            prev_main: 0.,
            first_frame: None,
            samples: Vec::new(),
            start_minute: 0.,
            rows: Vec::new(),
            roster,
            meta: serde_json::json!({ "matrix": matrix }),
        }
    }
    /// Longest the whole run should take after the first frame, with slack.
    pub fn deadline_secs(&self) -> u64 {
        let warm = self.warm_secs * self.warm_shots.len() as f32;
        let sections = (self.settle_secs + self.measure_secs) * self.plan.len() as f32;
        (warm + sections) as u64 + 240
    }
}

/// Runs in `First`: the gap since the previous frame started.
pub fn stamp_start(mut bench: ResMut<FrameBench>) {
    let now = Instant::now();
    bench.first_frame.get_or_insert_with(since_launch);
    if let Some(prev) = bench.frame_start.replace(now)
        && matches!(bench.phase, Phase::Measure(_))
    {
        let sample = Sample {
            interval: (now - prev).as_secs_f32() * 1e3,
            main: bench.prev_main,
            ..default()
        };
        bench.samples.push(sample);
    }
}

/// Runs in `Last`: this frame's main-thread work and snapshot handoff.
pub fn stamp_end(mut bench: ResMut<FrameBench>, feed: Res<Feed>) {
    let Some(start) = bench.frame_start else {
        return;
    };
    bench.prev_main = start.elapsed().as_secs_f32() * 1e3;
    // The newest sample holds the interval that ended as this frame began.
    // Pairing it with this frame's refresh is one frame off, which does not
    // change the percentiles and avoids a second buffer.
    if matches!(bench.phase, Phase::Measure(_))
        && let Some(last) = bench.samples.last_mut()
    {
        last.refresh = feed.refresh_cost.0.as_secs_f32() * 1e3;
        last.handoff = feed.refresh_cost.1;
    }
}

/// Runs in `Update` before `control`: moves through warm-up, settle and
/// measure phases, then writes the report and quits.
#[allow(clippy::too_many_arguments)]
pub fn drive(
    mut bench: ResMut<FrameBench>,
    mut v: ResMut<View>,
    mut watch: ResMut<observer::Watch>,
    feed: Res<Feed>,
    real: Res<Time<Real>>,
    meshes: Query<&ViewVisibility, With<Mesh3d>>,
    entities: Query<Entity>,
    window: Query<&Window, With<PrimaryWindow>>,
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    mut exit: MessageWriter<AppExit>,
) {
    let elapsed = bench.phase_start.elapsed().as_secs_f32();
    let minute = feed.view.minute as f64 + feed.view.fraction;
    match bench.phase {
        // Each phase's clock starts on the frame its camera and rate were set,
        // so a slow start-up never eats into warm-up or settling.
        Phase::Warm(i) => {
            if !bench.rate_sent {
                if !bench.warm_shots[i].apply(&mut v, &mut watch, &feed, real.elapsed_secs_f64()) {
                    eprintln!(
                        "No live News story at minute {}. Choose an ordinary minute with a live incident.",
                        feed.view.minute
                    );
                    exit.write(AppExit::error());
                    bench.phase = Phase::Finished;
                    return;
                }
                bench.rate_sent = feed.input.try_send(Cmd::Rate(0)).is_ok();
                bench.phase_start = Instant::now();
            } else if elapsed >= bench.warm_secs {
                bench.phase = if i + 1 < bench.warm_shots.len() {
                    Phase::Warm(i + 1)
                } else {
                    Phase::Settle(0)
                };
                bench.begin_phase();
            }
        }
        Phase::Settle(i) => {
            let section = bench.plan[i];
            if !bench.rate_sent {
                if !section
                    .shot
                    .apply(&mut v, &mut watch, &feed, real.elapsed_secs_f64())
                {
                    eprintln!(
                        "The matched News story is no longer live at minute {}.",
                        feed.view.minute
                    );
                    exit.write(AppExit::error());
                    bench.phase = Phase::Finished;
                    return;
                }
                bench.rate_sent = feed.input.try_send(Cmd::Rate(section.speed)).is_ok();
                bench.phase_start = Instant::now();
            } else if elapsed >= bench.settle_secs && feed.view.speed == section.speed {
                bench.phase = Phase::Measure(i);
                bench.begin_phase();
                bench.samples.clear();
                bench.start_minute = minute;
                feed.probe.take();
                feed.probe.on.store(true, Ordering::Relaxed);
            }
        }
        Phase::Measure(i) => {
            if elapsed >= bench.measure_secs {
                feed.probe.on.store(false, Ordering::Relaxed);
                let times = feed.probe.take();
                let visible = meshes.iter().filter(|m| m.get()).count();
                let row = row(
                    bench.plan[i],
                    elapsed,
                    &bench.samples,
                    &times,
                    (bench.start_minute, minute),
                    (meshes.iter().count(), visible, entities.iter().count()),
                );
                print_row(&row);
                bench.rows.push(row);
                bench.phase = if i + 1 < bench.plan.len() {
                    Phase::Settle(i + 1)
                } else {
                    Phase::Done
                };
                bench.begin_phase();
            }
        }
        Phase::Finished => {}
        Phase::Done => {
            bench.phase = Phase::Finished;
            let _ = feed.input.try_send(Cmd::Rate(0));
            let report = bench.report(&feed, window.single().ok(), adapter.as_deref());
            let path = format!("target/frame-bench-r{}.json", bench.roster);
            let text = serde_json::to_string_pretty(&report).unwrap_or_default();
            match std::fs::create_dir_all("target").and_then(|_| std::fs::write(&path, text)) {
                Ok(()) => {
                    println!("Frame bench report: {path}");
                    exit.write(AppExit::Success);
                }
                Err(error) => {
                    eprintln!("Cannot write {path}: {error}");
                    exit.write(AppExit::error());
                }
            }
        }
    }
}

impl FrameBench {
    fn begin_phase(&mut self) {
        self.phase_start = Instant::now();
        self.rate_sent = false;
    }

    fn report(
        &self,
        feed: &Feed,
        window: Option<&Window>,
        adapter: Option<&bevy::render::renderer::RenderAdapterInfo>,
    ) -> serde_json::Value {
        let mut meta = self.meta.clone();
        let commit = option_env!("ISLE_BUILD_COMMIT").unwrap_or("unknown (set ISLE_BUILD_COMMIT)");
        meta["commit"] = commit.into();
        meta["profile"] = if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
        .into();
        meta["os"] = std::env::consts::OS.into();
        meta["arch"] = std::env::consts::ARCH.into();
        meta["cpu_threads"] = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(0)
            .into();
        if let Some(a) = adapter {
            meta["adapter"] = serde_json::json!({
                "name": a.name,
                "backend": format!("{:?}", a.backend),
                "driver": a.driver,
                "driver_info": a.driver_info,
                "device_type": format!("{:?}", a.device_type),
            });
        }
        if let Some(w) = window {
            meta["window"] = serde_json::json!({
                "physical": [w.physical_width(), w.physical_height()],
                "scale_factor": w.scale_factor(),
                "present_mode": format!("{:?}", w.present_mode),
            });
        }
        meta["seed"] = feed.seed.into();
        meta["residents"] = feed.data.people.len().into();
        meta["roster"] = self.roster.into();
        meta["warm"] = serde_json::json!({
            "views": self.warm_shots.iter().map(|s| s.name()).collect::<Vec<_>>(),
            "secs_each": self.warm_secs, "paused": true,
            "settle_secs": self.settle_secs, "measure_secs": self.measure_secs,
        });
        meta["startup_secs"] = serde_json::json!({
            "world_ready": FEED_READY.get(),
            "first_frame": self.first_frame,
        });
        meta["gpu"] = "not measured: Bevy 0.18 render diagnostics give CPU spans on Metal".into();
        serde_json::json!({ "meta": meta, "rows": self.rows })
    }
}

/// Nearest-rank percentile of an already sorted slice; zero when empty.
fn pct(sorted: &[f32], p: f32) -> f32 {
    if sorted.is_empty() {
        return 0.;
    }
    let rank = ((p / 100. * sorted.len() as f32).ceil() as usize).clamp(1, sorted.len());
    sorted[rank - 1]
}

fn spread(mut values: Vec<f32>) -> serde_json::Value {
    values.sort_by(f32::total_cmp);
    let r = |x: f32| (x * 100.).round() / 100.;
    serde_json::json!({
        "n": values.len(),
        "p50": r(pct(&values, 50.)),
        "p95": r(pct(&values, 95.)),
        "p99": r(pct(&values, 99.)),
        "max": r(values.last().copied().unwrap_or(0.)),
        "sum": r(values.iter().sum()),
    })
}

fn row(
    section: Section,
    secs: f32,
    samples: &[Sample],
    times: &crate::bridge::BridgeTimes,
    (from, to): (f64, f64),
    (meshes, visible, entities): (usize, usize, usize),
) -> serde_json::Value {
    let frames: Vec<f32> = samples.iter().map(|s| s.interval).collect();
    let over = |ms: f32| frames.iter().filter(|&&f| f > ms).count();
    let wall_ms = secs * 1e3;
    let advanced: u32 = times.advance.iter().map(|a| a.1).sum();
    let advance_ms: f32 = times.advance.iter().map(|a| a.0).sum();
    serde_json::json!({
        "view": section.shot.name(),
        "speed": speed_name(section.speed),
        "secs": secs,
        "frame_ms": spread(frames.clone()),
        "fps_mean": if frames.is_empty() { 0. } else { frames.len() as f32 / secs },
        "frames_over_33ms": over(33.),
        "frames_over_100ms": over(100.),
        "main_ms": spread(samples.iter().map(|s| s.main).collect()),
        "wait_ms": spread(samples.iter().map(|s| (s.interval - s.main).max(0.)).collect()),
        "refresh_ms": spread(samples.iter().map(|s| s.refresh).collect()),
        "handoffs": samples.iter().filter(|s| s.handoff).count(),
        "sim_minutes_per_sec": advanced as f32 / secs,
        "published_minutes": [from, to],
        "advance_ms": spread(times.advance.iter().map(|a| a.0).collect()),
        "advance_ms_per_sim_minute": if advanced == 0 { 0. } else { advance_ms / advanced as f32 },
        "snapshot_build_ms": spread(times.build.clone()),
        "snapshots_missed": times.missed,
        "worker_busy_share": (1. - times.slept / wall_ms).clamp(0., 1.),
        "meshes": meshes,
        "visible_meshes": visible,
        "entities": entities,
    })
}

fn print_row(row: &serde_json::Value) {
    let f = |k: &str, p: &str| row[k][p].as_f64().unwrap_or(0.);
    println!(
        "bench {:<16} {:>6}  frame p50 {:6.2} p95 {:6.2} p99 {:6.2} ms  >33 {:>3} >100 {:>3}  \
         main p95 {:6.2}  refresh p95 {:5.2}  sim {:7.1} min/s  advance p95 {:6.2} ms  \
         build p95 {:5.2} ms  busy {:.2}",
        row["view"].as_str().unwrap_or(""),
        row["speed"].as_str().unwrap_or(""),
        f("frame_ms", "p50"),
        f("frame_ms", "p95"),
        f("frame_ms", "p99"),
        row["frames_over_33ms"],
        row["frames_over_100ms"],
        f("main_ms", "p95"),
        f("refresh_ms", "p95"),
        row["sim_minutes_per_sec"].as_f64().unwrap_or(0.),
        f("advance_ms", "p95"),
        f("snapshot_build_ms", "p95"),
        row["worker_busy_share"].as_f64().unwrap_or(0.),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn frame_bench_percentiles_use_nearest_rank() {
        let v: Vec<f32> = (1..=100).map(|n| n as f32).collect();
        assert_eq!(pct(&v, 50.), 50.);
        assert_eq!(pct(&v, 95.), 95.);
        assert_eq!(pct(&v, 99.), 99.);
        assert_eq!(pct(&[7.], 99.), 7.);
        assert_eq!(pct(&[], 50.), 0.);
    }

    #[test]
    fn frame_bench_roster_only_applies_to_bench_runs() {
        assert_eq!(roster(&args(&["--frame-bench-roster", "village"])), None);
        assert_eq!(
            roster(&args(&["--frame-bench", "--frame-bench-roster", "village"])),
            Some(sim_core::VILLAGE)
        );
        assert_eq!(
            roster(&args(&["--frame-bench", "--frame-bench-roster", "89"])),
            Some(89)
        );
        assert_eq!(roster(&args(&["--frame-bench"])), None);
    }

    #[test]
    fn frame_bench_smoke_is_small_and_matrix_covers_every_view() {
        let smoke = FrameBench::new(&args(&["--frame-bench"]), 1);
        assert_eq!(smoke.plan.len(), 3);
        let matrix = FrameBench::new(&args(&["--frame-bench", "--frame-bench-matrix"]), 1);
        assert_eq!(matrix.plan.len(), 12);
        assert!(matrix.deadline_secs() < 600);
    }

    #[test]
    fn frame_bench_row_counts_slow_frames_and_sim_rate() {
        let samples: Vec<Sample> = [16., 16., 40., 120.]
            .into_iter()
            .map(|interval| Sample {
                interval,
                main: 4.,
                ..default()
            })
            .collect();
        let times = crate::bridge::BridgeTimes {
            advance: vec![(30., 60), (30., 60)],
            build: vec![5.],
            missed: 0,
            slept: 0.,
        };
        let r = row(
            Section {
                shot: Shot::Harbor,
                speed: u32::MAX,
            },
            2.,
            &samples,
            &times,
            (0., 120.),
            (0, 0, 0),
        );
        assert_eq!(r["frames_over_33ms"], 2);
        assert_eq!(r["frames_over_100ms"], 1);
        assert_eq!(r["sim_minutes_per_sec"], 60.);
        assert_eq!(r["advance_ms_per_sim_minute"], 0.5);
        assert_eq!(r["worker_busy_share"], 1.);
        assert_eq!(r["speed"], "max");
    }
}
