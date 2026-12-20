//! Search the live roster and places without changing the camera's subject.
use crate::egui::{self, Context, Key, Modifiers, Ui};
use crate::{
    View,
    bridge::{Cmd, Feed},
    observer::Watch,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Target {
    Resident(usize),
    Place(usize),
}

impl Target {
    pub(crate) fn resident(self) -> Option<usize> {
        match self {
            Self::Resident(id) => Some(id),
            Self::Place(_) => None,
        }
    }
}

#[derive(Default)]
pub(crate) struct Finder {
    pub(crate) open: bool,
    focus: bool,
    pub(crate) query: String,
    row: usize,
}

#[derive(Clone, Copy)]
pub(crate) enum Action {
    Inspect,
    Locate,
    Follow,
}

fn rank(name: &str, detail: &str, words: &[&str]) -> Option<u8> {
    let name = name.to_lowercase();
    let detail = detail.to_lowercase();
    words
        .iter()
        .all(|word| name.contains(word) || detail.contains(word))
        .then(|| {
            if name == words.join(" ") {
                0
            } else if words.iter().all(|word| name.contains(word)) {
                1
            } else {
                2
            }
        })
}

struct Match<'a> {
    target: Target,
    name: &'a str,
    detail: String,
    rank: u8,
}

fn matches<'a>(feed: &'a Feed, query: &str) -> Vec<Match<'a>> {
    let folded = query.to_lowercase();
    let words: Vec<_> = folded.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let d = &feed.data;
    let mut results = Vec::new();
    for p in d.active_residents() {
        let i = p.id;
        let pose = &feed.view.poses[i];
        let place = &d.rooms[pose.room];
        let town = &d.settlements[d.district(pose.room)].name;
        let action = crate::panel::transit_activity(feed, i)
            .unwrap_or_else(|| crate::panel::finder_activity(pose.act));
        let detail = format!("{town} · {} · {action}", place.name);
        if let Some(rank) = rank(&p.name, &detail, &words) {
            results.push(Match {
                target: Target::Resident(p.id),
                name: &p.name,
                detail,
                rank,
            });
        }
    }
    for (id, room) in d.rooms.iter().enumerate() {
        let town = &d.settlements[d.district(id)].name;
        let detail = format!("{town} · Place");
        if let Some(rank) = rank(&room.name, &detail, &words) {
            results.push(Match {
                target: Target::Place(id),
                name: &room.name,
                detail,
                rank,
            });
        }
    }
    results.sort_by(|a, b| a.rank.cmp(&b.rank).then_with(|| a.name.cmp(b.name)));
    results
}

pub(crate) fn first_match(feed: &Feed, query: &str) -> Option<Target> {
    matches(feed, query).first().map(|row| row.target)
}

pub(crate) fn open(v: &mut View) {
    v.finder.open = true;
    v.finder.focus = true;
}

pub(crate) fn button(ui: &mut Ui, v: &mut View) {
    if ui
        .button("Find")
        .on_hover_text("Find a resident or place (Ctrl/⌘+F)")
        .clicked()
    {
        open(v);
    }
}

pub(crate) fn show(ctx: &Context, v: &mut View, feed: &Feed, watch: &mut Watch) {
    if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
        open(v);
    }
    let state = &mut v.finder;
    if !state.open {
        return;
    }
    let mut open = true;
    let mut chosen = None;
    let esc = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    if !esc {
        egui::Window::new("Find people and places")
            .open(&mut open)
            .collapsible(false)
            .default_width(410.)
            .show(ctx, |ui| {
                let key = |ui: &Ui, key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
                let (down, up, enter) = (
                    key(ui, Key::ArrowDown),
                    key(ui, Key::ArrowUp),
                    key(ui, Key::Enter),
                );
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut state.query)
                        .hint_text("e.g. Paz Moss or Co-op shop")
                        .desired_width(f32::INFINITY),
                );
                if std::mem::take(&mut state.focus) {
                    edit.request_focus();
                }
                if edit.changed() {
                    state.row = 0;
                }
                let results = matches(feed, &state.query);
                state.row = state.row.min(results.len().saturating_sub(1));
                if down {
                    state.row = (state.row + 1).min(results.len().saturating_sub(1));
                }
                if up {
                    state.row = state.row.saturating_sub(1);
                }
                if results.is_empty() {
                    ui.weak(if state.query.trim().is_empty() {
                        "Type part of a name to search."
                    } else {
                        "No matching people or places."
                    });
                    return;
                }
                egui::ScrollArea::vertical()
                    .max_height(255.)
                    .show(ui, |ui| {
                        for (i, row) in results.iter().enumerate() {
                            let response = ui.selectable_label(
                                i == state.row,
                                format!("{}\n{}", row.name, row.detail),
                            );
                            if response.clicked() {
                                state.row = i;
                            }
                            if response.double_clicked() {
                                chosen = Some((row.target, Action::Inspect));
                            }
                            if i == state.row && (down || up || edit.changed()) {
                                response.scroll_to_me(Some(egui::Align::Center));
                            }
                        }
                    });
                let target = results[state.row].target;
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button("Inspect")
                        .on_hover_text("Open details without moving the camera · Enter")
                        .clicked()
                        || enter
                    {
                        chosen = Some((target, Action::Inspect));
                    }
                    if ui.button("Locate").clicked() {
                        chosen = Some((target, Action::Locate));
                    }
                    if target.resident().is_some() && ui.button("Follow").clicked() {
                        chosen = Some((target, Action::Follow));
                    }
                });
            });
    }
    if esc || !open || chosen.is_some() {
        state.open = false;
    }
    if let Some((target, action)) = chosen {
        apply(v, feed, watch, target, action);
    }
}

pub(crate) fn apply(v: &mut View, feed: &Feed, watch: &mut Watch, target: Target, action: Action) {
    v.quiet_ui = false; // show the inspector, without touching camera or clock
    match (target, action) {
        (target, Action::Inspect) => {
            crate::navigation::remember(v);
            v.peek = Some(target);
            v.inspect = true;
            if let Target::Resident(id) = target {
                let _ = feed.input.try_send(Cmd::Select(id));
            }
        }
        (Target::Resident(id), action) => {
            watch.auto = false;
            crate::navigation::remember(v);
            crate::panel::select(v, feed, id);
            if matches!(action, Action::Follow) {
                v.follow = true;
                v.zoom = v.zoom.min(38.);
            } else {
                crate::panel::focus(v, crate::location(feed, id), 32.);
            }
        }
        (Target::Place(id), _) => {
            watch.auto = false;
            crate::panel::open_room(v, feed, id, Some(52.));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finder_ranks_partial_names_before_context_and_handles_punctuation() {
        assert_eq!(
            rank("Paz Moss", "Lantern Bay · Working", &["pa", "mo"]),
            Some(1)
        );
        assert_eq!(
            rank("Co-op shop", "Kettle Reach · Place", &["co-op"]),
            Some(1)
        );
        assert_eq!(rank("Market", "Lantern Bay · Place", &["market"]), Some(0));
        assert_eq!(rank("Paz Moss", "Lantern Bay · Working", &["bay"]), Some(2));
        assert_eq!(
            rank("Paz Moss", "Lantern Bay · Working", &["mo", "sleeping"]),
            None
        );
    }
}
