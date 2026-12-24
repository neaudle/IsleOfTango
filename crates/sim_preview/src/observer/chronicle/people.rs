//! What two residents have been through together: where they stand now and
//! their shared history, latest first.
use super::{Go, book, room_name};
use crate::bridge::Feed;
use crate::chronicle::Page;
use crate::chronicle::social::{People, Record, headline, news_event, pair};
use bevy_egui::egui;
use sim_core::{Event, Id, Over, Payload};

struct Ledger<'a> {
    feed: &'a Feed,
    people: &'a People,
    record: &'a Record,
    go: Option<Go>,
}

pub(super) fn pair_page(ui: &mut egui::Ui, feed: &Feed, a: Id, b: Id) -> Option<Go> {
    let tales = &feed.view.tales;
    let mut ledger = Ledger {
        feed,
        people: &tales.people,
        record: &tales.social,
        go: None,
    };
    ledger.relationship(ui, a, b);
    ledger.go
}

impl Ledger<'_> {
    fn name(&self, who: Id) -> &str {
        self.feed
            .data
            .people
            .get(who)
            .map_or("Someone", |p| &p.name)
    }

    fn link(&mut self, ui: &mut egui::Ui, text: impl Into<egui::WidgetText>, page: Page) {
        if ui.link(text).clicked() {
            self.go = Some(Go::Page(page));
        }
    }

    fn relationship(&mut self, ui: &mut egui::Ui, a: Id, b: Id) {
        ui.heading(format!("{} and {}", self.name(a), self.name(b)));
        ui.horizontal_wrapped(|ui| {
            for who in [a, b] {
                self.link(ui, self.name(who).to_owned(), Page::Life { who, day: None });
            }
        });
        ui.strong(self.people.status(a, b));
        for ((who, _), tie) in [(a, b), (b, a)].into_iter().zip(self.people.between(a, b)) {
            if let Some(rift) = tie.and_then(|tie| tie.rift) {
                ui.label(format!(
                    "{} still holds {} responsible.",
                    self.name(who),
                    self.name(rift.blame)
                ));
            }
        }
        ui.separator();
        let kept: Vec<_> = self
            .record
            .shared(a, b)
            .rev()
            .filter(|e| match e.payload {
                Payload::Amends { quarrel, .. } | Payload::Urged { quarrel, .. } => {
                    !self.record.events.contains_key(&quarrel)
                }
                _ => true,
            })
            .collect();
        let book = &self.feed.view.chronicle;
        let older: Vec<_> = book
            .of_person(a)
            .into_iter()
            .rev()
            .filter(|m| {
                m.peer.is_some_and(|peer| pair(m.actor, peer) == pair(a, b))
                    && !self.record.events.contains_key(&m.event)
            })
            .collect();
        if kept.is_empty() && older.is_empty() {
            ui.weak("Nothing they have been through together is remembered yet.");
        }
        for e in kept.iter().take(12) {
            self.moment(ui, e);
        }
        if kept.len() > 12 || !older.is_empty() {
            ui.collapsing("Earlier", |ui| {
                for e in kept.iter().skip(12) {
                    self.moment(ui, e);
                }
                for m in older {
                    self.link(
                        ui,
                        format!("{} · {}", book::clock(m.time), m.sentence),
                        m.page(),
                    );
                }
            });
        }
    }

    fn moment(&mut self, ui: &mut egui::Ui, e: &Event) {
        ui.push_id(e.id, |ui| {
            ui.weak(format!(
                "{} · {}",
                book::clock(e.time),
                room_name(&self.feed.data, e.room)
            ));
            ui.label(self.description(e));
            if let Payload::Quarrel { blame, .. } = e.payload {
                if let Some(b) = e.peer {
                    ui.label(format!(
                        "{} blamed {}. {} blamed {}.",
                        self.name(e.actor),
                        self.name(blame[0]),
                        self.name(b),
                        self.name(blame[1])
                    ));
                }
                let steps: Vec<_> = self
                    .record
                    .resolve(self.record.reconciliations.get(&e.id))
                    .collect();
                let amended = steps
                    .iter()
                    .any(|e| matches!(e.payload, Payload::Amends { .. }));
                if !amended {
                    ui.weak("They have not made it up.");
                }
                for step in steps {
                    ui.label(format!(
                        "{} · {}",
                        book::clock(step.time),
                        self.description(step)
                    ));
                }
            }
            ui.add_space(6.);
        });
    }

    fn description(&self, e: &Event) -> String {
        let actor = self.name(e.actor);
        let peer = e.peer.map_or("someone", |id| self.name(id));
        match &e.payload {
            Payload::Decision(plan) if plan.is_amends_visit() => format!(
                "{actor} set out for {} to make peace with {peer}.",
                room_name(&self.feed.data, plan.to)
            ),
            Payload::Quarrel { over, .. } => {
                let reason = match over {
                    Over::Unpaid => "over an unreturned favor",
                    Over::Words => match self.record.exchange(e).map(|e| &e.payload) {
                        Some(Payload::Exchange { intent, .. }) if intent == "complain" => {
                            "after a complaint turned sharp"
                        }
                        Some(Payload::Exchange { intent, .. }) if intent == "disagree" => {
                            "after a disagreement"
                        }
                        _ => "over sharp words",
                    },
                };
                format!("{actor} and {peer} fell out {reason}.")
            }
            Payload::Urged { with, .. } => format!(
                "{actor} urged {peer} to make peace with {}.",
                self.name(*with)
            ),
            Payload::Amends { days, mediator, .. } => {
                let time = match days {
                    0 => "within a day".into(),
                    1 => "after a day".into(),
                    n => format!("after {n} days"),
                };
                let help = mediator.map_or(String::new(), |m| {
                    format!(" with encouragement from {}", self.name(m))
                });
                format!("{actor} and {peer} made up {time}{help}.")
            }
            Payload::Exchange {
                intent, aid: None, ..
            } => match intent.as_str() {
                "make amends" | "apologize" => format!("{peer} heard {actor} out."),
                "complain" => format!("{actor} complained to {peer}."),
                _ => format!("{actor} and {peer} disagreed."),
            },
            Payload::Exchange { aid: Some(aid), .. }
                if e.parents.iter().any(|id| {
                    self.record.events.get(id).is_some_and(|parent| {
                        matches!(parent.payload, Payload::Amends { .. })
                            && parent.peer.is_some_and(|other| {
                                (parent.actor == e.actor && Some(other) == e.peer)
                                    || (Some(parent.actor) == e.peer && other == e.actor)
                            })
                    })
                }) =>
            {
                let helper = self.name(aid.helper);
                let recipient = self.name(aid.recipient);
                format!("{helper} made time to help {recipient} after they made up.")
            }
            Payload::Failure if e.detail == "keep away" => {
                format!("{actor} kept away from {peer}.")
            }
            Payload::Failure => format!("{peer} turned down {actor}’s attempt to make peace."),
            Payload::Stranded { .. } => {
                format!("{actor} and {peer} were turned back at the quay together.")
            }
            _ => news_event(e).map_or_else(
                || e.detail.clone(),
                |(tale, a, b)| format!("{}.", headline(tale, self.name(a), self.name(b))),
            ),
        }
    }
}
