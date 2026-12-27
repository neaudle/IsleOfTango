//! Pinned residents and places, each with what it is doing now and one
//! change since the viewer last looked. Clicking a name inspects without
//! moving the camera; Follow and Go are separate buttons.
use super::{Watch, clock, news};
use crate::{
    View,
    bridge::{Feed, Frame},
    finder::{self, Target},
};
use bevy_egui::egui;
use serde::{Deserialize, Serialize};
use sim_core::{Act, Content};

/// What a saved entry looked like when the viewer last saw it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Look<I = usize> {
    Resident {
        act: Act,
        room: I,
        dest: I,
        partner: Option<I>,
    },
    Room {
        here: Vec<I>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Seen {
    minute: u64,
    /// The newest event in the log at that moment; later stories are new.
    newest: Option<u64>,
    look: Look,
}

/// Event IDs only identify stories within the current run.
#[derive(Serialize, Deserialize)]
struct SavedSeen {
    minute: u64,
    look: Look<String>,
}

impl<I> Look<I> {
    fn map<J>(self, room_key: impl Fn(I) -> J, resident: impl Fn(I) -> Option<J>) -> Look<J> {
        match self {
            Look::Resident {
                act,
                room,
                dest,
                partner,
            } => Look::Resident {
                act,
                room: room_key(room),
                dest: room_key(dest),
                partner: partner.and_then(resident),
            },
            Look::Room { here } => Look::Room {
                here: here.into_iter().filter_map(resident).collect(),
            },
        }
    }
}

impl Seen {
    pub(super) fn encode(&self, names: &[&str], keys: &[&str]) -> String {
        let saved = SavedSeen {
            minute: self.minute,
            look: self.look.clone().map(
                |i| keys.get(i).copied().unwrap_or_default().to_owned(),
                |i| names.get(i).map(|name| (*name).to_owned()),
            ),
        };
        serde_json::to_string(&saved).expect("last-seen data is JSON serializable")
    }

    pub(super) fn decode(text: &str, names: &[&str], keys: &[&str]) -> Option<Self> {
        let saved: SavedSeen = serde_json::from_str(text).ok()?;
        Some(Self {
            minute: saved.minute,
            newest: None,
            look: saved.look.map(
                |key| {
                    keys.iter()
                        .position(|value| *value == key)
                        .unwrap_or(usize::MAX)
                },
                |name| names.iter().position(|value| *value == name),
            ),
        })
    }
}

/// One watchlist line, ready to draw.
#[derive(Debug)]
pub(crate) struct Row {
    pub pin: Target,
    pub name: String,
    pub now: String,
    pub change: String,
    /// Something happened since the viewer last looked.
    pub fresh: bool,
    /// The resident or place is not in this world (or not on the island), so
    /// only removing it is offered.
    pub missing: bool,
}

fn act_word(act: Act) -> &'static str {
    match act {
        Act::Sleep => "asleep",
        Act::Wake => "waking up",
        Act::Work => "working",
        Act::Assist => "helping",
        Act::Eat => "eating",
        Act::Talk => "talking",
        Act::Personal => "at a pastime",
        Act::Rest => "resting",
        Act::Wait => "waiting",
        Act::Service => "recharging",
        Act::MendBoat => "mending a skiff",
        Act::Fetch | Act::Supply => "on an errand",
        Act::Travel => "travelling",
    }
}

fn room_name(d: &Content, r: usize) -> &str {
    d.rooms.get(r).map_or("somewhere unrecorded", |r| &r.name)
}

fn person(d: &Content, i: usize) -> &str {
    d.people.get(i).map_or("someone", |p| &p.name)
}

/// Up to two names, then how many more.
fn names(d: &Content, who: &[usize]) -> String {
    let mut out: Vec<&str> = who.iter().take(2).map(|&i| person(d, i)).collect();
    let more = who.len().saturating_sub(2);
    let more = format!("{more} more");
    if who.len() > 2 {
        out.push(&more);
    }
    match out.as_slice() {
        [] => String::new(),
        [one] => (*one).to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

fn duration(minutes: u64) -> String {
    match minutes {
        0 => "just now".into(),
        m if m < 60 => format!("{m} min"),
        m => format!("{}h {:02}m", m / 60, m % 60),
    }
}

/// Who is in room `j` in this frame.
fn occupants(d: &Content, f: &Frame, j: usize) -> Vec<usize> {
    f.poses
        .iter()
        .enumerate()
        .filter(|(i, p)| p.room == j && *i < d.people.len())
        .map(|(i, _)| i)
        .collect()
}

/// How the entry looks now, or `None` when it is not in this world.
pub(super) fn look(d: &Content, f: &Frame, pin: Target) -> Option<Look> {
    match pin {
        Target::Resident(i) => {
            let p = f.poses.get(i).filter(|_| i < d.people.len())?;
            Some(Look::Resident {
                act: p.act,
                room: p.room,
                dest: p.dest,
                partner: p.partner.filter(|&q| q != i),
            })
        }
        Target::Place(j) => (j < d.rooms.len()).then(|| Look::Room {
            here: occupants(d, f, j),
        }),
    }
}

pub(super) fn seen_now(d: &Content, f: &Frame, pin: Target) -> Option<Seen> {
    Some(Seen {
        minute: f.minute,
        newest: Some(f.events.iter().map(|e| e.id).max().unwrap_or(0)),
        look: look(d, f, pin)?,
    })
}

/// The newest top story about this entry since it was last seen.
fn story_since(d: &Content, f: &Frame, pin: Target, seen: &Seen) -> Option<String> {
    let newest = seen.newest?;
    news::stories(&f.events)
        .into_iter()
        .filter(|(section, e)| {
            *section == news::Section::Highlights && e.id > newest && e.time >= seen.minute
        })
        .find(|(_, e)| match pin {
            Target::Resident(i) => e.actor == i || e.peer == Some(i),
            Target::Place(j) => news::place(e) == j,
        })
        .map(|(_, e)| {
            format!(
                "At {}: {}",
                clock(e.time),
                news::headline(d, &f.events, e, &f.vessels)
            )
        })
}

/// The one change worth reading, from the old look to the new.
fn difference(d: &Content, old: &Look, new: &Look) -> Option<String> {
    match (old, new) {
        (
            Look::Resident {
                act: a0,
                room: r0,
                partner: p0,
                ..
            },
            Look::Resident {
                act: a1,
                room: r1,
                dest,
                partner: p1,
            },
        ) => {
            if r0 != r1 {
                // While travelling, the live line already names where to.
                return Some(match a1 {
                    Act::Travel if dest == r0 => {
                        format!("stepped out, heading back to {}", room_name(d, *r0))
                    }
                    Act::Travel => format!("left {}", room_name(d, *r0)),
                    _ => format!("moved from {} to {}", room_name(d, *r0), room_name(d, *r1)),
                });
            }
            if a0 != a1 {
                return Some(format!("was {}, now {}", act_word(*a0), act_word(*a1)));
            }
            if p0 != p1 {
                return Some(match (p0, p1) {
                    (_, Some(p)) => format!("now with {}", person(d, *p)),
                    (Some(p), None) => format!("no longer with {}", person(d, *p)),
                    (None, None) => return None,
                });
            }
            None
        }
        (Look::Room { here: h0 }, Look::Room { here: h1 }) => {
            let came: Vec<usize> = h1.iter().filter(|i| !h0.contains(i)).copied().collect();
            let went: Vec<usize> = h0.iter().filter(|i| !h1.contains(i)).copied().collect();
            let mut parts = Vec::new();
            if !came.is_empty() {
                parts.push(format!("{} arrived", names(d, &came)));
            }
            if !went.is_empty() {
                parts.push(format!("{} left", names(d, &went)));
            }
            (!parts.is_empty()).then(|| parts.join(" · "))
        }
        _ => None,
    }
}

/// The watchlist line for one entry.
pub(super) fn row(d: &Content, f: &Frame, pin: Target, seen: Option<&Seen>, on: bool) -> Row {
    let mut out = Row {
        pin,
        name: String::new(),
        now: String::new(),
        change: String::new(),
        fresh: false,
        missing: false,
    };
    let current = look(d, f, pin);
    match pin {
        Target::Resident(i) => {
            out.name = d
                .people
                .get(i)
                .map_or_else(|| "Unknown resident".into(), |p| p.name.clone());
            out.now = match (d.people.get(i), f.poses.get(i)) {
                (None, _) => "is no longer in this world".into(),
                (_, None) => "is not on the island".into(),
                (_, Some(p)) => {
                    let mut text = news::doing(d, f, i);
                    if p.act != Act::Travel && p.start <= f.minute {
                        text += &format!(" · {}", duration(f.minute - p.start));
                    }
                    text
                }
            };
        }
        Target::Place(j) => {
            out.name = d
                .rooms
                .get(j)
                .map_or_else(|| "Unknown place".into(), |r| r.name.clone());
            out.now = match &current {
                None => "is no longer in this world".into(),
                Some(Look::Room { here }) if here.is_empty() => "empty".into(),
                Some(Look::Room { here }) => format!("{} here: {}", here.len(), names(d, here)),
                Some(_) => String::new(),
            };
        }
    }
    let Some(current) = current else {
        out.missing = true;
        out.change = "Nothing to show; remove it or wait for them to return.".into();
        return out;
    };
    if on {
        out.change = "On screen now".into();
        return out;
    }
    let Some(seen) = seen else {
        out.change = "Watching from now".into();
        return out;
    };
    let since = clock(seen.minute);
    if let Some(story) = story_since(d, f, pin, seen) {
        out.change = story;
        out.fresh = true;
    } else if let Some(change) = difference(d, &seen.look, &current) {
        out.change = format!("Since {since}: {change}");
        out.fresh = true;
    } else {
        out.change = format!("No change since {since}");
    }
    out
}

/// Whether the viewer is looking at this entry right now.
fn on_camera(v: &View, pin: Target) -> bool {
    match (v.peek, pin) {
        (Some(peek), _) => peek == pin,
        (None, Target::Resident(i)) => v.follow && v.ferry.is_none() && v.selected == i,
        (None, Target::Place(j)) => v.room == Some(j),
    }
}

impl Watch {
    pub(super) fn pins(&self) -> Vec<Target> {
        let people = self.marks.iter().map(|&i| Target::Resident(i));
        people
            .chain(self.rooms.iter().map(|&j| Target::Place(j)))
            .collect()
    }

    /// Takes a fresh look at entries without one, and at whatever the viewer
    /// is watching now, so "since" always means since last seen.
    pub(super) fn refresh_seen(&mut self, d: &Content, f: &Frame, v: &View) {
        let pins = self.pins();
        self.seen.retain(|pin, _| pins.contains(pin));
        if f.poses.is_empty() {
            return;
        }
        for pin in pins {
            if (!self.seen.contains_key(&pin) || on_camera(v, pin))
                && let Some(seen) = seen_now(d, f, pin)
            {
                self.seen.insert(pin, seen);
            }
        }
    }

    /// The watchlist lines, in bookmark order.
    pub(super) fn rows(&self, d: &Content, f: &Frame, v: &View) -> Vec<Row> {
        self.pins()
            .into_iter()
            .map(|pin| row(d, f, pin, self.seen.get(&pin), on_camera(v, pin)))
            .collect()
    }


}

pub(crate) fn pin_button(ui: &mut egui::Ui, watch: &mut Watch, target: Target) {
    let (list, id) = match target {
        Target::Resident(i) => (&mut watch.marks, i),
        Target::Place(j) => (&mut watch.rooms, j),
    };
    let pinned = list.contains(&id);
    use crate::icons::{self, Icon};
    let label = icons::pad(if pinned { "Unpin" } else { "Pin" });
    let button = ui.add(egui::Button::new(label).selected(pinned));
    icons::mark(ui, &button, if pinned { Icon::Pinned } else { Icon::Pin }, pinned, None);
    if button.clicked() {
        if pinned {
            list.retain(|&i| i != id);
            watch.seen.remove(&target);
        } else {
            list.push(id);
        }
    }
}

pub(crate) fn read(ui: &mut egui::Ui, feed: &Feed, v: &mut View, watch: &mut Watch) {
    let (d, f) = (&feed.data, &feed.view);
    watch.refresh_seen(d, f, v);
    let rows = watch.rows(d, f, v);
    if rows.is_empty() {
        ui.weak("Nothing pinned yet. Click a resident or a place and choose Pin.");
    }
    let fresh = rows.iter().filter(|r| r.fresh).count();
    let mut chosen = None;
    if fresh > 0 {
        ui.weak(format!("{fresh} changed since you last looked"));
    }
    for r in &rows {
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            let dot = if r.fresh { "●" } else { "○" };
            let colour = if r.fresh {
                crate::theme::LAMP
            } else {
                ui.visuals().weak_text_color()
            };
            ui.colored_label(colour, dot);
            let label = egui::RichText::new(&r.name).strong();
            if r.missing {
                ui.label(label);
            } else if ui
                .link(label)
                .on_hover_text("Inspect without moving the camera")
                .clicked()
            {
                chosen = Some((r.pin, finder::Action::Inspect));
            }
            ui.label(&r.now);
        });
        ui.horizontal_wrapped(|ui| {
            let mut change = egui::RichText::new(&r.change).size(12.);
            if r.fresh {
                change = change.color(crate::theme::LAMP);
            } else {
                change = change.weak();
            }
            ui.add(egui::Label::new(change).truncate())
                .on_hover_text(&r.change);
        });
        ui.horizontal_wrapped(|ui| {
            if !r.missing {
                let (label, action, hover) = match r.pin {
                    Target::Resident(_) => (
                        "Follow",
                        finder::Action::Follow,
                        "Lock the camera to this resident",
                    ),
                    Target::Place(_) => ("Go", finder::Action::Locate, "Move the camera here"),
                };
                if ui.small_button(label).on_hover_text(hover).clicked() {
                    chosen = Some((r.pin, action));
                }
            }
            pin_button(ui, watch, r.pin);
        });
    }
    if let Some((pin, action)) = chosen {
        finder::apply(v, feed, watch, pin, action);
        if let Some(seen) = seen_now(d, f, pin) {
            watch.seen.insert(pin, seen);
        }
    }
}

impl Watch {
    /// Only the live TV strip records a visit. Replays borrow the island's
    /// clock and poses and must never mark intervening stories as seen.
    pub(crate) fn televised(&mut self, feed: &Feed, who: usize) {
        let f = &feed.view;
        let newest = f.events.first().map_or(0, |e| e.id);
        if self.channels.first().is_some_and(|(id, seen)| {
            *id == who && seen.minute == f.minute && seen.newest == Some(newest)
        }) {
            return;
        }
        if let Some(seen) = seen_now(&feed.data, f, Target::Resident(who)) {
            self.channels.retain(|(id, _)| *id != who);
            self.channels.insert(0, (who, seen));
            let mut rank = 0;
            self.channels.retain(|(id, _)| {
                rank += 1;
                rank <= 6 || self.marks.contains(id)
            });
        }
    }

    pub(crate) fn returns(&self, feed: &Feed, current: Option<usize>) -> Vec<(usize, Row, Option<u64>)> {
        let mut rows = Vec::new();
        for who in self.channels.iter().map(|c| c.0).chain(self.marks.iter().copied()) {
            if Some(who) == current || rows.iter().any(|(id, _, _)| *id == who)
                || !feed.data.people.get(who).is_some_and(|p| p.is_active())
            {
                continue;
            }
            let pin = Target::Resident(who);
            let seen = self.channels.iter().find(|c| c.0 == who).map(|c| &c.1)
                .into_iter().chain(self.seen.get(&pin))
                .filter(|s| s.minute <= feed.view.minute)
                .max_by_key(|s| (s.minute, s.newest));
            let r = row(&feed.data, &feed.view, pin, seen, false);
            if !r.missing {
                rows.push((who, r, seen.and_then(|s| s.newest)));
            }
        }
        rows
    }
}
