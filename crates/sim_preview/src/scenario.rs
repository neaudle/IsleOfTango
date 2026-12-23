//! Opens one half of a paired scenario file in the ordinary Preview.
//!
//! `sim_preview --scenario FILE` opens the intervention and `--scenario-control`
//! the matched control. Both are built by `Plan::play`, the same driver the
//! `sim_doctor --spec` report uses, so the event IDs the report prints are the
//! events this window holds. Preview opens when the condition is lifted, so the
//! live world afterwards carries on exactly as the report's run does. This is
//! playback of a written file, not an editor: nothing here changes the world.
//!
//! The Log gains a Scenario section: where this run first differs from the other
//! one, which event kinds moved, and the followed resident's events that only one
//! run recorded. Events in this run are links that open the Log entry with its
//! causes and effects; events from the other run are plain text, because they
//! never happened in this world.

use crate::View;
use crate::bridge::Feed;
use crate::chronicle::stories::TaleCache;
use bevy_egui::egui;
use sim_core::{Event, Sim};
use sim_doctor::scenario::spec::{Arm, Line, Paired, Spec, stamp};
use std::sync::OnceLock;

/// The scenario this window opened, fixed for the whole session.
pub struct Opened {
    pub path: String,
    pub arm: Arm,
    pub paired: Paired,
    pub follow: usize,
    /// This run's copies of the events the section links to. The Log only keeps
    /// recent events, so these let a link opened later still show its entry.
    pub kept: Vec<Event>,
}

static OPENED: OnceLock<Opened> = OnceLock::new();

/// The scenario this window opened, if any.
pub fn opened() -> Option<&'static Opened> {
    OPENED.get()
}

/// A world ready to hand to `Feed::from_ready`.
pub struct Launch {
    pub seed: u64,
    pub minute: u64,
    pub sim: Sim,
    pub tales: TaleCache,
}

/// What this run and the other run recorded where they first differ.
pub fn first_difference(paired: &Paired, arm: Arm) -> Option<(&str, Option<&Line>, Option<&Line>)> {
    let d = paired.divergence.as_ref()?;
    let (here, there) = match arm {
        Arm::Control => (&d.control, &d.intervention),
        Arm::Intervention => (&d.intervention, &d.control),
    };
    Some((d.time.as_str(), here.as_ref(), there.as_ref()))
}

/// The followed resident's events only this run, then only the other run, recorded.
pub fn only(paired: &Paired, arm: Arm) -> (&[Line], &[Line]) {
    match arm {
        Arm::Control => (&paired.only_control, &paired.only_intervention),
        Arm::Intervention => (&paired.only_intervention, &paired.only_control),
    }
}

/// Reads the file, runs the paired report and plays this arm up to the minute
/// Preview opens at. `minute` is the `--minute` the viewer asked for; an
/// earlier minute is moved to the end of the window, because the live world
/// cannot lift the condition by itself.
pub fn open(path: &str, arm: Arm, minute: Option<u64>) -> Result<Launch, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read scenario file {path:?}: {e}"))?;
    let plan = Spec::parse(&text).and_then(Spec::plan).map_err(|e| e.0)?;
    let paired = plan.compare().map_err(|e| e.0)?;
    let at = match minute {
        Some(m) if m < plan.opens_at() => {
            println!(
                "Scenario {}: --minute {m} is before the window ends; opening at {}",
                plan.spec.id,
                stamp(plan.opens_at())
            );
            plan.opens_at()
        }
        Some(m) => m,
        None => plan.opens_at(),
    };
    let (here, _) = only(&paired, arm);
    let mut wanted: Vec<u64> = here.iter().map(|l| l.id).collect();
    if let Some((_, Some(line), _)) = first_difference(&paired, arm) {
        wanted.push(line.id);
    }
    let mut tales: Option<TaleCache> = None;
    let mut kept: Vec<Event> = Vec::new();
    let sim = plan
        .play(arm, at, |sim| {
            tales.get_or_insert_with(|| TaleCache::new(sim)).absorb(sim);
            for e in &sim.state().events {
                if wanted.contains(&e.id) && !kept.iter().any(|k| k.id == e.id) {
                    kept.push(e.clone());
                }
            }
        })
        .map_err(|e| e.0)?;
    let tales = tales.expect("play shows the world before its first step");
    print!("{}", paired.text());
    println!(
        "Preview opens the {} run at {}{}",
        arm.name(),
        stamp(at),
        match arm {
            Arm::Intervention => " (add --scenario-control for the matched control)",
            Arm::Control => " (drop --scenario-control for the intervention)",
        }
    );
    let launch = Launch {
        seed: plan.spec.seed,
        minute: at,
        sim,
        tales,
    };
    let _ = OPENED.set(Opened {
        path: path.to_string(),
        arm,
        follow: plan.follow,
        paired,
        kept,
    });
    Ok(launch)
}

/// Points a fresh window at the followed resident with the Log filtered to them
/// and the first difference in this run open, when it has already happened.
pub fn frame(v: &mut View, feed: &Feed) {
    let Some(o) = opened() else { return };
    v.selected = o.follow;
    v.follow = true;
    v.inspect = true;
    v.zoom = 38.;
    v.history = true;
    v.person = o.paired.follow.clone();
    let _ = feed.input.try_send(crate::bridge::Cmd::Select(o.follow));
    if let Some((_, Some(line), _)) = first_difference(&o.paired, o.arm)
        && line.time <= feed.view.minute
    {
        v.event = Some(line.id);
    }
}

/// The Scenario section of the Log.
pub fn section(ui: &mut egui::Ui, v: &mut View, feed: &Feed) {
    let Some(o) = opened() else { return };
    let p = &o.paired;
    let now = feed.view.minute;
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("Scenario · {} run", o.arm.name()));
        ui.label(p.title.as_deref().unwrap_or(&p.id));
        ui.weak(match o.arm {
            Arm::Intervention => format!("{} from {}", p.condition, p.window),
            Arm::Control => format!(
                "unchanged world; the other run has {} from {}",
                p.condition, p.window
            ),
        });
        if ui.link(format!("Follow {}", p.follow)).clicked() {
            crate::panel::select_resident(v, feed, o.follow);
            v.follow = true;
            v.zoom = 45.;
        }
    })
    .response
    .on_hover_text(format!(
        "Seed {}, {} people. Open the {} run with: sim_preview --scenario {}{}",
        p.seed,
        p.people,
        o.arm.other().name(),
        o.path,
        if o.arm == Arm::Intervention {
            " --scenario-control"
        } else {
            ""
        }
    ));
    let link = |ui: &mut egui::Ui, v: &mut View, l: &Line| {
        let text = format!("{} #{} {} · {}", stamp(l.time), l.id, l.kind, l.detail);
        if l.time > now {
            ui.weak(format!("{text} (later in this run)"));
        } else if ui.link(text).clicked() {
            if !v.story_events.iter().any(|e| e.id == l.id)
                && let Some(e) = o.kept.iter().find(|e| e.id == l.id)
            {
                v.story_events.push(e.clone());
            }
            v.visit_event(l.id);
        }
    };
    match first_difference(p, o.arm) {
        None => {
            ui.weak("Both runs recorded the same events.");
        }
        Some((time, here, there)) => {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("First difference at {time}. This run:"));
                match here {
                    Some(l) => link(ui, v, l),
                    None => {
                        ui.weak("no further events");
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Other run:");
                match there {
                    Some(l) => ui.weak(format!("{} {} · {}", stamp(l.time), l.kind, l.detail)),
                    None => ui.weak("no further events"),
                };
            });
        }
    }
    if !p.kinds.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label("Event kinds that moved:");
            for k in p.kinds.iter().take(5) {
                let (here, there) = match o.arm {
                    Arm::Control => (k.control, k.intervention),
                    Arm::Intervention => (k.intervention, k.control),
                };
                ui.weak(format!("{} {here} here, {there} there", k.kind));
            }
        });
    }
    let (here, there) = only(p, o.arm);
    if !here.is_empty() {
        ui.label(format!("{}'s events only in this run:", p.follow));
        for l in here {
            ui.horizontal_wrapped(|ui| link(ui, v, l));
        }
    }
    if !there.is_empty() {
        ui.label(format!("{}'s events only in the other run:", p.follow));
        for l in there {
            ui.weak(format!("{} {} · {}", stamp(l.time), l.kind, l.detail));
        }
    }
}
