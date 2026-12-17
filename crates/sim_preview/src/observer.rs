//! Observer aids that read the kernel's published frame and never write to it:
//! a village news feed of notable events, a census of what everyone is doing
//! now, bookmarks for residents and rooms, and an auto-camera that goes to
//! whatever is most worth watching. Only the camera and selection change.
use crate::{View, bridge::*, scene::center};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use sim_core::Act;

#[derive(Resource, Default)]
pub struct Watch {
    pub news: bool,
    pub marks: Vec<usize>,
    pub rooms: Vec<usize>,
    pub auto: bool,
    pub pip: bool,
    /// Real seconds at which the auto-camera may move again.
    next: f32,
}

fn clock(minute: u64) -> String {
    format!("{:02}:{:02}", minute % 1440 / 60, minute % 60)
}

/// How worth watching a published event is, or zero for housekeeping.
fn weight(system: &str, kind: &str) -> u32 {
    match (system, kind) {
        ("social", "declined") => 5,
        ("social", "accepted") => 3,
        ("resources", _) => 2,
        ("items", "crafted") => 3,
        (_, "repair") | (_, "Repair") => 3,
        _ => 0,
    }
}

fn go(v: &mut View, feed: &Feed, who: usize) {
    v.room = None;
    v.selected = who;
    v.inspect = true;
    v.follow = true;
    v.zoom = 30.;
    let _ = feed.input.try_send(Cmd::Select(who));
}

pub fn ui(
    mut contexts: EguiContexts,
    feed: Res<Feed>,
    mut view: ResMut<View>,
    mut watch: ResMut<Watch>,
    time: Res<Time>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let (d, f) = (&feed.data, &feed.view);
    let v = &mut *view;
    let now = time.elapsed_secs();

    // Auto-camera: the resident with the most notable recent events, else the
    // fullest room of people at an activity.
    if watch.auto && now >= watch.next {
        let mut score = vec![0u32; d.people.len()];
        for e in f
            .events
            .iter()
            .filter(|e| f.minute.saturating_sub(e.time) <= 90)
        {
            let w = weight(&e.system, &e.kind);
            score[e.actor] += w;
            if let Some(p) = e.peer {
                score[p] += w;
            }
        }
        let mut crowd = vec![0u32; d.rooms.len()];
        for a in &f.poses {
            if matches!(a.act, Act::Talk | Act::Personal | Act::Work | Act::Eat) {
                crowd[a.room] += 1;
            }
        }
        for (i, a) in f.poses.iter().enumerate() {
            score[i] += crowd[a.room] / 3;
            // Don't stay with the same person: that is not a change of scene.
            if v.follow && i == v.selected {
                score[i] = score[i].saturating_sub(4);
            }
        }
        if let Some((best, _)) = score
            .iter()
            .enumerate()
            .max_by_key(|&(i, s)| (*s, usize::MAX - i))
        {
            go(v, &feed, best);
        }
        watch.next = now + 14.;
    }

    let mut open = watch.news;
    egui::Window::new("Village news")
        .open(&mut open)
        .default_pos([20., 80.])
        .default_width(380.)
        .show(ctx, |ui| {
            // What the village is doing at this minute.
            let mut census = [0usize; 11];
            for a in &f.poses {
                census[a.act as usize] += 1;
            }
            let acts = [
                (Act::Sleep, "asleep"),
                (Act::Work, "working"),
                (Act::Assist, "helping"),
                (Act::Eat, "eating"),
                (Act::Talk, "talking"),
                (Act::Personal, "at a pastime"),
                (Act::Travel, "travelling"),
                (Act::Rest, "resting"),
            ];
            let line: Vec<String> = acts
                .iter()
                .filter(|(a, _)| census[*a as usize] > 0)
                .map(|(a, what)| format!("{} {what}", census[*a as usize]))
                .collect();
            ui.label(format!("{}  {}", clock(f.minute), line.join(" · ")));
            ui.separator();
            ui.horizontal(|ui| {
                ui.checkbox(&mut watch.auto, "Auto camera")
                    .on_hover_text("Every 14 s go to whoever is in the most notable situation");
                if ui.button("★ Bookmark selected").clicked() && !watch.marks.contains(&v.selected)
                {
                    watch.marks.push(v.selected);
                }
                if let Some(j) = v.room
                    && ui.button("★ Bookmark room").clicked()
                    && !watch.rooms.contains(&j)
                {
                    watch.rooms.push(j);
                }
            });
            let mut drop_person = None;
            let mut drop_room = None;
            ui.horizontal_wrapped(|ui| {
                for &i in &watch.marks {
                    if ui.button(format!("★ {}", d.people[i].name)).clicked() {
                        go(v, &feed, i);
                    }
                    if ui
                        .small_button("x")
                        .on_hover_text("Remove bookmark")
                        .clicked()
                    {
                        drop_person = Some(i);
                    }
                }
                for &j in &watch.rooms {
                    if ui.button(format!("★ {}", d.rooms[j].name)).clicked() {
                        v.inspect = true;
                        v.follow = false;
                        v.room = Some(j);
                        v.aim = center(&d.rooms[j]);
                        v.zoom = 40.;
                    }
                    if ui.small_button("x").clicked() {
                        drop_room = Some(j);
                    }
                }
            });
            if let Some(i) = drop_person {
                watch.marks.retain(|&m| m != i);
            }
            if let Some(j) = drop_room {
                watch.rooms.retain(|&m| m != j);
            }
            ui.separator();
            egui::ScrollArea::vertical()
                .max_height(360.)
                .show(ui, |ui| {
                    let mut shown = 0;
                    for e in f.events.iter() {
                        if weight(&e.system, &e.kind) == 0 {
                            continue;
                        }
                        let who = &d.people[e.actor].name;
                        let with = e
                            .peer
                            .map(|p| format!(" with {}", d.people[p].name))
                            .unwrap_or_default();
                        let text = format!(
                            "{}  {who}{with}: {} {} ({})",
                            clock(e.time),
                            e.kind,
                            e.detail.split('|').next().unwrap_or(""),
                            d.rooms[e.room].name
                        );
                        if ui.link(text).clicked() {
                            go(v, &feed, e.actor);
                        }
                        shown += 1;
                        if shown >= 40 {
                            break;
                        }
                    }
                    if shown == 0 {
                        ui.weak("A quiet stretch: nothing notable in the recent events.");
                    }
                });
        });
    watch.news = open;
    Ok(())
}
