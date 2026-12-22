use super::{Go, book, room_name};
use crate::bridge::Feed;
use crate::chronicle::Page;
use crate::chronicle::social::{People, Record, headline, news_event, pair};
use bevy_egui::egui;
use sim_core::{Event, Id, Over, Payload, Tiding};
use std::collections::BTreeSet;

pub(super) enum View {
    Village,
    Resident(Id),
    Pair(Id, Id),
    News(u64),
}

#[derive(Default)]
pub(super) struct Browser {
    filter: String,
    listener: Option<Id>,
}

struct Ledger<'a> {
    feed: &'a Feed,
    people: &'a People,
    record: &'a Record,
    go: Option<Go>,
}

impl Browser {
    pub(super) fn show(&mut self, ui: &mut egui::Ui, feed: &Feed, view: View) -> Option<Go> {
        let tales = &feed.view.tales;
        let mut ledger = Ledger {
            feed,
            people: &tales.people,
            record: &tales.social,
            go: None,
        };
        match view {
            View::Village => ledger.village(ui, &mut self.filter),
            View::Resident(who) => ledger.resident(ui, who, &mut self.listener),
            View::Pair(a, b) => ledger.relationship(ui, a, b),
            View::News(origin) => ledger.news(ui, origin, &mut self.listener),
        }
        ledger.go
    }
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

    fn resident_link(&mut self, ui: &mut egui::Ui, who: Id) {
        self.link(ui, self.name(who).to_owned(), Page::Relationships(who));
    }

    fn pair_link(&mut self, ui: &mut egui::Ui, a: Id, b: Id, label: String) {
        let (a, b) = pair(a, b);
        self.link(ui, label, Page::Pair(a, b));
    }

    fn village(&mut self, ui: &mut egui::Ui, filter: &mut String) {
        ui.heading("People");
        ui.horizontal(|ui| {
            ui.label("Find a resident");
            ui.text_edit_singleline(filter);
        });
        let query = filter.trim().to_lowercase();
        if !query.is_empty() {
            self.roster(ui, &query);
        }

        ui.separator();
        ui.heading("Village relationships");
        ui.weak(format!("As of {}", book::clock(self.people.now)));
        let mut friendships = BTreeSet::new();
        let mut disputes = BTreeSet::new();
        for (a, bonds) in self.people.bonds.iter().enumerate() {
            for &b in bonds.keys() {
                match self.people.status(a, b) {
                    "Friends" => {
                        friendships.insert(pair(a, b));
                    }
                    "Falling-out" => {
                        disputes.insert(pair(a, b));
                    }
                    _ => {}
                }
            }
        }

        let circles: Vec<_> = self
            .people
            .circles
            .iter()
            .filter(|c| c.len() >= 3)
            .collect();
        egui::CollapsingHeader::new(format!("Friendship circles ({})", circles.len()))
            .default_open(true)
            .show(ui, |ui| {
                if circles.is_empty() {
                    ui.weak("No group of three or more linked by friendship yet.");
                }
                for members in circles {
                    ui.horizontal_wrapped(|ui| {
                        for &who in members {
                            self.resident_link(ui, who);
                        }
                    });
                }
            });
        self.connections(ui, "Friendships", friendships);
        self.connections(ui, "Current falling-outs", disputes);

        ui.separator();
        ui.heading("News around the village");
        ui.weak("Recorded tellings, including accounts that listeners doubted.");
        let mut seen = BTreeSet::new();
        let origins: Vec<_> = self
            .record
            .events
            .values()
            .rev()
            .filter_map(|e| {
                let Payload::Tell { origin, .. } = e.payload else {
                    return None;
                };
                seen.insert(origin).then_some((origin, e.as_ref()))
            })
            .collect();
        if origins.is_empty() {
            ui.weak("No news has been passed on in the available record.");
        }
        for &(origin, telling) in origins.iter().take(6) {
            self.news_link(ui, origin, telling);
        }
        if origins.len() > 6 {
            ui.collapsing("Earlier news", |ui| {
                for &(origin, telling) in origins.iter().skip(6) {
                    self.news_link(ui, origin, telling);
                }
            });
        }
        if query.is_empty() {
            ui.separator();
            ui.collapsing("All residents", |ui| self.roster(ui, ""));
        }
    }

    fn roster(&mut self, ui: &mut egui::Ui, query: &str) {
        let mut ids: Vec<_> = self
            .feed
            .data
            .people
            .iter()
            .enumerate()
            .filter(|(_, p)| p.machine.is_none() && p.name.to_lowercase().contains(query))
            .map(|(id, _)| id)
            .collect();
        ids.sort_by_key(|&id| self.name(id));
        if ids.is_empty() {
            ui.weak("No residents match.");
        }
        ui.horizontal_wrapped(|ui| {
            for who in ids {
                self.resident_link(ui, who);
            }
        });
    }

    fn connections(&mut self, ui: &mut egui::Ui, title: &str, pairs: BTreeSet<(Id, Id)>) {
        ui.collapsing(format!("{title} ({})", pairs.len()), |ui| {
            for (a, b) in pairs {
                self.pair_link(ui, a, b, format!("{} and {}", self.name(a), self.name(b)));
            }
        });
    }

    fn news_link(&mut self, ui: &mut egui::Ui, origin: u64, telling: &Event) {
        if let Some((tale, a, b)) = news_event(telling) {
            let count = self.record.tellings.get(&origin).map_or(0, Vec::len);
            let count = if count == 1 {
                "1 telling".to_owned()
            } else {
                format!("{count} tellings")
            };
            self.link(
                ui,
                format!(
                    "{} · {count} · last told {}",
                    headline(tale, self.name(a), self.name(b)),
                    book::clock(telling.time)
                ),
                Page::News(origin),
            );
        }
    }

    fn resident(&mut self, ui: &mut egui::Ui, who: Id, listener: &mut Option<Id>) {
        ui.heading(format!("{}’s relationships", self.name(who)));
        if ui.link("Find on the island").clicked() {
            self.go = Some(Go::Resident(who));
        }
        self.link(ui, "Other Chronicle moments", Page::Person(who));
        ui.separator();
        ui.strong("Current relationships");
        ui.weak(format!("As of {}", book::clock(self.people.now)));
        if let Some(group) = self
            .people
            .circles
            .iter()
            .find(|g| g.len() >= 3 && g.contains(&who))
        {
            ui.horizontal_wrapped(|ui| {
                ui.label("In a friendship circle with");
                for &member in group.iter().filter(|&&member| member != who) {
                    self.resident_link(ui, member);
                }
            });
        }
        let current: BTreeSet<_> = self
            .people
            .bonds
            .iter()
            .enumerate()
            .flat_map(|(i, bonds)| {
                bonds.keys().filter_map(move |&j| {
                    if i == who {
                        Some(j)
                    } else if j == who {
                        Some(i)
                    } else {
                        None
                    }
                })
            })
            .collect();
        if current.is_empty() {
            ui.weak("No current bonds recorded.");
        }
        for (status, label) in [
            ("Friends", "Friends"),
            ("Falling-out", "Falling-outs"),
            ("Acquaintances", "Acquaintances"),
        ] {
            let peers: Vec<_> = current
                .iter()
                .copied()
                .filter(|&other| self.people.status(who, other) == status)
                .collect();
            if !peers.is_empty() {
                egui::CollapsingHeader::new(format!("{label} ({})", peers.len()))
                    .default_open(status != "Acquaintances")
                    .show(ui, |ui| {
                        for other in peers {
                            self.pair_link(ui, who, other, self.name(other).to_owned());
                        }
                    });
            }
        }
        let earlier: BTreeSet<_> = self
            .record
            .peers(who)
            .filter(|p| !current.contains(p))
            .collect();
        if !earlier.is_empty() {
            ui.collapsing("Earlier relationships", |ui| {
                for other in earlier {
                    self.pair_link(ui, who, other, self.name(other).to_owned());
                }
            });
        }
        ui.separator();
        ui.strong(format!("News {} currently carries", self.name(who)));
        if let Some(tidings) = self.people.tidings.get(who).filter(|t| !t.is_empty()) {
            for t in tidings.iter().rev() {
                if ui
                    .link(headline(t.tale, self.name(t.who), self.name(t.other)))
                    .clicked()
                {
                    *listener = Some(who);
                    self.go = Some(Go::Page(Page::News(t.origin)));
                }
                ui.weak(self.account(t));
            }
        } else {
            ui.weak("No news currently held.");
        }
    }

    fn relationship(&mut self, ui: &mut egui::Ui, a: Id, b: Id) {
        ui.heading(format!("{} and {}", self.name(a), self.name(b)));
        ui.horizontal_wrapped(|ui| {
            self.resident_link(ui, a);
            self.resident_link(ui, b);
        });
        ui.separator();
        ui.strong(format!("Now · {}", self.people.status(a, b)));
        ui.weak(format!("As of {}", book::clock(self.people.now)));
        for ((who, other), tie) in [(a, b), (b, a)].into_iter().zip(self.people.between(a, b)) {
            if let Some(tie) = tie {
                ui.label(format!(
                    "{}’s trust in {} is {:+}.",
                    self.name(who),
                    self.name(other),
                    tie.trust
                ));
                if let Some(rift) = tie.rift {
                    ui.label(format!(
                        "{} still holds {} responsible.",
                        self.name(who),
                        self.name(rift.blame)
                    ));
                }
            }
        }
        ui.separator();
        ui.heading("Shared history");
        ui.weak("Recorded social exchanges and remembered moments, latest first.");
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
            ui.weak("No shared moments in the available record.");
        }
        for e in kept.iter().take(12) {
            self.moment(ui, e);
        }
        if kept.len() > 12 || !older.is_empty() {
            ui.collapsing("More shared moments", |ui| {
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
                    ui.weak("No reconciliation recorded for this falling-out.");
                }
                for step in steps {
                    ui.label(format!(
                        "{} · {}",
                        book::clock(step.time),
                        self.description(step)
                    ));
                    if self.record.tellings.contains_key(&step.id) {
                        self.link(ui, "Follow news of the reconciliation", Page::News(step.id));
                    }
                }
            }
            if self.record.tellings.contains_key(&e.id) {
                self.link(ui, "Follow the news", Page::News(e.id));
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

    fn account(&self, t: &Tiding) -> String {
        let source = if t.hops == 0 {
            "Saw it firsthand".to_owned()
        } else {
            format!("Heard from {}", self.name(t.from))
        };
        let blame = t
            .blame
            .map_or(String::new(), |id| format!(" · blames {}", self.name(id)));
        format!("{source} · {}% sure{blame}", t.confidence)
    }

    fn news(&mut self, ui: &mut egui::Ui, origin: u64, listener: &mut Option<Id>) {
        let source = self.record.events.get(&origin);
        let tellings = self.record.tellings.get(&origin);
        let versions = self.record.resolve(tellings);
        let topic = source
            .and_then(|e| news_event(e))
            .or_else(|| self.record.resolve(tellings).find_map(news_event))
            .or_else(|| {
                self.people
                    .tidings
                    .iter()
                    .flatten()
                    .find(|t| t.origin == origin)
                    .map(|t| (t.tale, t.who, t.other))
            });
        if let Some((tale, a, b)) = topic {
            ui.heading(headline(tale, self.name(a), self.name(b)));
            self.pair_link(ui, a, b, "See their relationship".into());
        } else {
            ui.heading("News trail");
        }
        ui.separator();
        ui.strong("What the observer can trace");
        if let Some(e) = source {
            ui.label(format!(
                "Began {} at {}. {}",
                book::clock(e.time),
                room_name(&self.feed.data, e.room),
                self.description(e)
            ));
        } else if let Some(m) = self.feed.view.chronicle.moment(origin) {
            self.link(
                ui,
                format!("Began {} · {}", book::clock(m.time), m.sentence),
                m.page(),
            );
        } else {
            ui.weak("The original event is outside the available record.");
        }
        ui.separator();
        ui.strong("What one resident currently carries");
        egui::ComboBox::from_id_salt("news-listener")
            .selected_text(listener.map_or("Choose a resident", |id| self.name(id)))
            .show_ui(ui, |ui| {
                for (id, p) in self
                    .feed
                    .data
                    .people
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.machine.is_none())
                {
                    ui.selectable_value(listener, Some(id), &p.name);
                }
            });
        if let Some(who) = *listener {
            let mut accounts = self.people.accounts(who, origin).peekable();
            if accounts.peek().is_none() {
                ui.label(if self.record.heard(origin, who) {
                    format!(
                        "{} heard a version earlier and currently holds none.",
                        self.name(who)
                    )
                } else {
                    format!(
                        "No telling to {} is recorded, and they hold no account of this news.",
                        self.name(who)
                    )
                });
            }
            for t in accounts {
                ui.label(self.account(t));
            }
        }
        ui.separator();
        ui.strong("Recorded tellings");
        if tellings.is_none() {
            ui.weak("No retellings in the available record.");
        }
        for e in versions {
            let Payload::Tell {
                hops,
                confidence,
                believed,
                garbled,
                blame,
                ref moved,
                ..
            } = e.payload
            else {
                continue;
            };
            let Some(to) = e.peer else { continue };
            ui.add_space(4.);
            ui.weak(format!(
                "{} · {}",
                book::clock(e.time),
                room_name(&self.feed.data, e.room)
            ));
            ui.horizontal_wrapped(|ui| {
                self.resident_link(ui, e.actor);
                ui.label("told");
                self.resident_link(ui, to);
                ui.weak(if hops <= 1 {
                    "from a firsthand account".to_owned()
                } else {
                    format!("{} retellings from the firsthand account", hops - 1)
                });
            });
            let verdict = if believed {
                format!("{} believed it ({confidence}% sure).", self.name(to))
            } else {
                format!("{} doubted it ({confidence}% sure).", self.name(to))
            };
            ui.label(verdict);
            if let Some(blamed) = blame {
                ui.label(format!(
                    "This version blamed {}{}.",
                    self.name(blamed),
                    if garbled {
                        ", reversing the blame from the teller’s source"
                    } else {
                        ""
                    }
                ));
            }
            for &(who, change) in moved {
                ui.weak(format!(
                    "{}’s trust in {} moved by {change:+}.",
                    self.name(to),
                    self.name(who)
                ));
            }
        }
    }
}
