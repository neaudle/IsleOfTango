pub(crate) mod asked;
mod asked_sync;
mod cold_store;
pub(crate) mod join;
mod ecosystem;
pub(crate) use ecosystem::visit_town;
mod map_labels;
mod place;
mod replay;
mod reading;
mod run_until;
mod talk;
mod toolbar;
mod screened;
mod soccer;
mod voices;
mod whispered;
pub(crate) mod pointing;

use crate::console::Keys as _;
use super::*;
use egui::{Color32 as C, FontId, Pos2, RichText, pos2};
use crate::icons::{self, Icon};
use crate::theme;
const GOLD: C = theme::LAMP;
const MINT: C = theme::GLASS;
const BLUE: C = theme::HARBOUR;
fn label(p: &egui::Painter, at: Pos2, text: &str, c: C) {
    let font = FontId::proportional(12.);
    let g = p.layout_no_wrap(text.into(), font, c);
    let rect = egui::Rect::from_center_size(at, g.size());
    p.rect_filled(
        rect.expand2(egui::vec2(4., 2.)),
        4.,
        theme::scrim(205),
    );
    p.galley(rect.min, g, c);
}

fn supply_travel_leg(
    d: &sim_core::Content,
    f: &bridge::Frame,
    fleet: &ferry::Fleet,
    i: usize,
) -> String {
    let a = &f.poses[i];
    let next = &d.rooms[a.target].name;
    if let Some((s, _)) = fleet.passenger(i) {
        let destination = &d.settlements[d.district(s.id.to)].name;
        format!("{} · {destination}", s.phase())
    } else if let Some(voyage) = a.voyage {
        f.voyage_caption(d, &voyage)
    } else {
        format!("Walking to {next}")
    }
}

pub(crate) fn salt_status(
    d: &sim_core::Content,
    f: &bridge::Frame,
    counter: sim_core::SaltCounter,
) -> String {
    if counter.bags == 0 {
        "Salt counter closed · shelf empty".into()
    } else if let Some(who) = f.salt_server(d, counter) {
        format!(
            "{} serving salt · {} bags on the shelf",
            d.people[who].name, counter.bags
        )
    } else {
        format!(
            "Salt stocked · {} bags awaiting counter staff",
            counter.bags
        )
    }
}

fn supply_caption(
    d: &sim_core::Content,
    f: &bridge::Frame,
    fleet: &ferry::Fleet,
    i: usize,
) -> Option<(String, String)> {
    let a = &f.poses[i];
    if let Some((task, place)) =
        crate::parcels::caption(d, f, i).or_else(|| freight::caption(d, f, i))
    {
        return Some((format!("{} · {task}", d.people[i].name), place));
    }
    if let Some((task, place)) = services::caption(d, f, i) {
        return Some((format!("{} · {task}", d.people[i].name), place));
    }
    let trip = a.order?;
    let item = &d.items[trip.part].name;
    let depot = &d.containers[trip.cabinet].name;
    let station = &d.rooms[trip.to].name;
    let site = &d.settlements[d.district(trip.to)].name;
    let load = if trip.lifted == u64::MAX {
        format!("{site} needs a {item} from the {depot}")
    } else {
        format!("Carrying {item} to {site} · {station}\nFrom the {depot}")
    };
    let here = &d.rooms[a.room].name;
    let leg = if a.act == Act::Travel && (a.start..a.end).contains(&f.minute) {
        supply_travel_leg(d, f, fleet, i)
    } else if trip.lifted == u64::MAX && a.room == trip.from {
        format!("Picking up at {here}")
    } else if trip.lifted != u64::MAX && a.room == trip.to {
        format!("At {station} for handoff")
    } else {
        format!("At {here}")
    };
    Some((load, leg))
}


/// The caption over the one whose birthday it is, once they are at the
/// table: who sat down with them, and who was asked but could not come.
fn birthday_caption(
    d: &sim_core::Content,
    f: &bridge::Frame,
    i: usize,
) -> Option<(String, String)> {
    let t = f.birthday.as_ref()?;
    if t.celebrant != i || f.poses[i].room != t.venue || !t.arrived.contains(&i) {
        return None;
    }
    let names = |who: &[usize]| {
        who.iter()
            .filter(|&&j| j != i)
            .map(|&j| d.people[j].name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let table = &d.rooms[t.venue].name;
    let with = names(&t.arrived[..]);
    let load = match (t.held, with.is_empty()) {
        (true, false) => format!("Birthday supper with {with}"),
        (true, true) => "Birthday supper".to_string(),
        (false, false) => format!("Waiting for a birthday supper with {with}"),
        (false, true) => format!("Waiting at the {table} for a birthday supper"),
    };
    let leg = if !t.missed.is_empty() {
        format!("Missed it: {}", names(&t.missed[..]))
    } else if !t.expected.is_empty() {
        format!("Still to come: {}", names(&t.expected[..]))
    } else {
        format!("At the {table} table")
    };
    Some((load, leg))
}

/// How long after a lost thing comes home its caption stays over the owner.
const LOST_AFTERGLOW: u64 = 180;

/// The caption over a resident in the story of a lost thing: the finder
/// carrying it and why, and the owner once it is back in their hands.
fn lost_caption(d: &sim_core::Content, f: &bridge::Frame, i: usize) -> Option<(String, String)> {
    use sim_core::{FindEnd, FindStage};
    let (l, what, place) = f.lost.as_ref()?;
    let who = |j: usize| d.people[j].name.as_str();
    let venue = &d.rooms[l.venue].name;
    match l.stage {
        FindStage::Found if l.finder == Some(i) => {
            let load = match l.named_by {
                Some(w) if w == l.owner => {
                    format!(
                        "Carrying {}'s {what}\n{} knew them for their own",
                        who(l.owner),
                        who(w)
                    )
                }
                Some(w) if w != i => format!(
                    "Carrying {}'s {what}\n{} saw them set down at the {venue}",
                    who(l.owner),
                    who(w)
                ),
                Some(_) => format!(
                    "Carrying {}'s {what}\nSaw them set down at the {venue}",
                    who(l.owner)
                ),
                None => format!("Found {what} at the {venue}\nNobody has said whose yet"),
            };
            let leg = match l.named_by {
                Some(_) => format!("Taking them back to {}", who(l.owner)),
                None if f.poses[i].act == sim_core::Act::Talk => "Asking who left them".to_string(),
                None => "Asking around".to_string(),
            };
            Some((load, leg))
        }
        FindStage::Shelved if l.owner == i => {
            let sim_core::Place::Stored(c) = *place else {
                return None;
            };
            Some((
                format!("Lost {what} at the {venue}"),
                format!("Waiting in the {}", d.containers[c].name),
            ))
        }
        FindStage::Closed(end)
            if l.owner == i
                && matches!(end, FindEnd::Returned | FindEnd::Collected)
                && f.minute < l.closed_at + LOST_AFTERGLOW =>
        {
            let finder = who(l.finder?);
            let load = match end {
                FindEnd::Returned => format!("Got the {what} back from {finder}"),
                _ => {
                    let shelf = l
                        .shelf
                        .map_or(String::new(), |c| d.containers[c].name.clone());
                    format!("Collected the {what} from the {shelf}\nleft there by {finder}")
                }
            };
            let leg = match l.named_by {
                Some(w) if w != l.owner && Some(w) != l.finder => {
                    format!("{} had seen whose they were", who(w))
                }
                _ => format!("Left behind at the {venue}"),
            };
            Some((load, leg))
        }
        _ => None,
    }
}

fn resident_detail(feed: &Feed, v: &View, i: usize, subject: bool) -> Option<(String, String)> {
    let (d, f) = (&feed.data, &feed.view);
    let a = &f.poses[i];
    if (subject || (!v.follow && v.span <= 120.
        && (f.freight.iter().any(|truck| truck.driver == Some(i))
            || f.services.iter().any(|vehicle| vehicle.driver == Some(i))
            || a.order.is_some_and(|trip| trip.lifted != u64::MAX))))
        && let Some(caption) = supply_caption(d, f, &feed.fleet, i)
    {
        return Some(caption);
    }
    if v.span < 80. && let Some(lesson) = a.chisel_lesson.filter(|lesson| !lesson.mentor) {
        return Some((lesson.caption(d), d.rooms[a.room].name.clone()));
    }
    if v.span < 120. {
        if let Some(child) = a.family_care {
            let action = if f.poses[child].act == Act::Personal {
                "Playing with"
            } else {
                "Caring for"
            };
            return Some((format!("{action} {}", d.people[child].name), d.rooms[a.room].name.clone()));
        }
        if let Some(caption) = birthday_caption(d, f, i) {
            return Some(caption);
        }
    }
    let browsing = !v.follow && !v.inspect;
    if subject || (browsing && v.span > 120.) {
        return lost_caption(d, f, i);
    }
    None
}

fn draw_supply_caption(p: &egui::Painter, at: Pos2, text: String) {
    let area = p.clip_rect().shrink(8.);
    let padding = egui::vec2(8., 5.);
    let max_width = (area.width() - 2. * padding.x).min(440.);
    if max_width < 100. {
        return;
    }
    let galley = p.layout(text, FontId::proportional(16.), MINT, max_width);
    let size = galley.size() + 2. * padding;
    if size.x > area.width() || size.y > area.height() {
        return;
    }
    let x = (at.x - size.x / 2.).clamp(area.left(), area.right() - size.x);
    let top = if at.y + 18. + size.y <= area.bottom() {
        at.y + 18.
    } else {
        at.y - 18. - size.y
    };
    let rect =
        egui::Rect::from_min_size(pos2(x, top.clamp(area.top(), area.bottom() - size.y)), size);
    let edge = if rect.top() > at.y {
        rect.top()
    } else {
        rect.bottom()
    };
    let tip = pos2(at.x.clamp(rect.left() + 5., rect.right() - 5.), edge);
    p.line_segment([at + (tip - at).normalized() * 10., tip], (1.5, MINT));
    p.circle_stroke(at, 10., (2., MINT));
    p.rect_filled(rect, 5., theme::NIGHT);
    p.galley(rect.min + padding, galley, MINT);
}

/// The dish a resident is eating at home: the telling line first (who made
/// it and how it came off the stove), then taste, making and any choice made
/// for a particular person one click further. An untraced portion says so.
fn plate_section(ui: &mut egui::Ui, feed: &Feed, i: usize) {
    let Some(plate) = feed.view.poses.get(i).and_then(|a| a.plate) else {
        return;
    };
    let story = sim_core::plate::plate_story(&feed.data, i, &plate);
    ui.separator();
    ui.colored_label(GOLD, format!("On the plate · {}", story.headline));
    ui.label(&story.taste);
    if let Some(care) = &story.care {
        ui.label(care);
    } else if plate.batch.is_some() {
        ui.weak("No one chose this pot for a particular person.");
    }
    if !story.making.is_empty() {
        ui.collapsing("How it was made", |ui| {
            for line in &story.making {
                ui.label(line);
            }
        });
    }
    ui.separator();
}

/// The last suppers a resident hosted and whether each guest came back, and
/// from the guest's side, who fed them.
fn kitchen_circle(
    ui: &mut egui::Ui,
    v: &mut View,
    feed: &Feed,
    watch: &mut observer::Watch,
    i: usize,
) {
    use sim_core::welcome::WelcomeStage;
    let (d, f) = (&feed.data, &feed.view);
    let served = |w: &&sim_core::welcome::Welcome| !w.supper_note.is_empty();
    let hosted: Vec<_> = f
        .welcomes
        .iter()
        .rev()
        .filter(|w| w.host == i)
        .filter(served)
        .take(4)
        .collect();
    let fed: Vec<_> = f
        .welcomes
        .iter()
        .rev()
        .filter(|w| w.guest == i)
        .filter(served)
        .take(2)
        .collect();
    if hosted.is_empty() && fed.is_empty() {
        return;
    }
    ui.separator();
    let mut open = |ui: &mut egui::Ui, id: u64| {
        if ui
            .small_button("Log")
            .on_hover_text("Open in the Chronicle")
            .clicked()
        {
            watch.chronicle.open_page(crate::chronicle::Page::Event(id));
        }
    };
    if !hosted.is_empty() {
        ui.colored_label(GOLD, format!("At {}'s table lately", d.people[i].name));
    }
    for w in hosted {
        ui.horizontal_wrapped(|ui| {
            if ui.link(&d.people[w.guest].name).clicked() {
                select(v, feed, w.guest);
            }
            let back = match w.stage {
                WelcomeStage::CheckedIn { .. } => "came back to look in",
                WelcomeStage::Served { .. } => "fed, not back yet",
                _ => "has not come back",
            };
            ui.weak(back);
            if let Some(id) = w.supper() {
                open(ui, id);
            }
        });
        ui.weak(&w.supper_note);
        if !w.visit_note.is_empty() {
            ui.weak(&w.visit_note);
        }
    }
    for w in fed {
        ui.horizontal_wrapped(|ui| {
            ui.label("Fed by");
            if ui.link(&d.people[w.host].name).clicked() {
                select(v, feed, w.host);
            }
            if let Some(id) = w.supper() {
                open(ui, id);
            }
        });
        ui.weak(if w.visit_note.is_empty() {
            &w.supper_note
        } else {
            &w.visit_note
        });
    }
}

pub(crate) fn select(v: &mut View, feed: &Feed, i: usize) {
    crate::navigation::change_camera(v, |v| {
        navigation::inspect_target(v, feed, finder::Target::Resident(i));
    });
}

pub(crate) fn select_resident(v: &mut View, feed: &Feed, i: usize) {
    v.embodiment = None;
    v.ferry = None;
    v.room = None;
    v.peek = None;
    v.peek_ferry = None;
    v.selected = i;
    v.cut = true;
    if let Some(p) = feed.view.poses.get(i) {
        crate::navigation::open_interior(v, &feed.data, p.room);
    }
    v.follow &= feed.data.people[i].is_active();
    v.inspect = true;
    let _ = feed.input.try_send(Cmd::Select(i));
}
fn resident_family(
    ui: &mut egui::Ui,
    v: &mut View,
    watch: &mut observer::Watch,
    feed: &Feed,
    id: usize,
) {
    let data = &feed.data;
    let person = &data.people[id];
    ui.weak(&data.bodies[person.body].name);
    if let Some(at) = person.born_at {
        ui.label(format!(
            "Born on day {} at {:02}:{:02}",
            at / 1440 + 1,
            at / 60 % 24,
            at % 60
        ));
        ui.label(if person.ready_for_floor_play(feed.view.minute) {
            "Infant · Naps and floor play"
        } else {
            "Newborn · Sleeps between care visits"
        });
        ui.weak(&person.history);
    }
    if let Some(child) = feed.view.poses[id].family_care {
        let action = if feed.view.poses[child].act == Act::Personal {
            "Playing on the floor with"
        } else {
            "Caring for"
        };
        ui.label(format!("{action} {}", data.people[child].name));
    }
    ui.collapsing("Family tree", |ui| {
        use crate::navigation::{Destination, Source, go};

        let mut link = |ui: &mut egui::Ui, relative: usize| {
            let relative = &data.people[relative];
            let label = if relative.is_active() {
                relative.name.clone()
            } else {
                format!("{} (inactive)", relative.name)
            };
            if ui.link(label).clicked() {
                go(
                    v,
                    feed,
                    watch,
                    Destination::Follow(relative.id, None),
                    Source::Scene,
                );
            }
        };
        let mut row = |ui: &mut egui::Ui, label: &str, relatives: &[usize]| {
            if !relatives.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.weak(label);
                    for &relative in relatives {
                        link(ui, relative);
                    }
                });
            }
        };

        for (depth, ancestors) in ancestor_generations(data, id).into_iter().enumerate().rev() {
            let label = match depth {
                0 => "Parents".to_string(),
                1 => "Grandparents".to_string(),
                _ => format!("Ancestors · {} generations back", depth + 1),
            };
            row(ui, &label, &ancestors);
        }
        ui.label(&person.name);
        row(ui, "Carers", &person.family.caregivers);
        let children: Vec<_> = data
            .people
            .iter()
            .filter(|relative| relative.family.parents.contains(&id))
            .map(|relative| relative.id)
            .collect();
        let cared_for: Vec<_> = data
            .people
            .iter()
            .filter(|relative| relative.family.caregivers.contains(&id))
            .map(|relative| relative.id)
            .collect();
        row(ui, "Children", &children);
        row(ui, "Cares or cared for", &cared_for);

        if let Some(parent) = person.body_parent() {
            ui.weak(format!(
                "Shares {}’s body shape and natural colouring.",
                data.people[parent].name
            ));
        }
        if person.family.parents.is_empty()
            && person.family.caregivers.is_empty()
            && children.is_empty()
            && cared_for.is_empty()
        {
            ui.weak("No known family links.");
        }

        ui.collapsing("Family history", |ui| {
            let mut found = false;
            for entry in feed.view.chronicle.entries().filter(|entry| {
                let child_milestone = matches!(
                    entry.what.as_str(),
                    "family/birth" | "family/ready for floor play" | "family/first game"
                ) && (children.contains(&entry.actor)
                    || cared_for.contains(&entry.actor));
                entry.what.starts_with("family/") && (entry.involves(id) || child_milestone)
            }) {
                found = true;
                let label = format!("{} · {}", crate::chronicle::clock(entry.time), entry.detail);
                if ui.link(label).clicked() {
                    go(
                        v,
                        feed,
                        watch,
                        Destination::Chronicle(entry.page()),
                        Source::Scene,
                    );
                }
            }
            if !found {
                ui.weak("No family milestones recorded yet.");
            }
        });
    });
}

fn ancestor_generations(data: &sim_core::Content, id: usize) -> Vec<Vec<usize>> {
    let mut seen = std::collections::HashSet::from([id]);
    let mut generations = Vec::new();
    let mut frontier = vec![id];
    loop {
        let parents: Vec<_> = frontier
            .iter()
            .flat_map(|&relative| data.people[relative].family.parents.iter().copied())
            .filter(|&parent| seen.insert(parent))
            .collect();
        if parents.is_empty() {
            return generations;
        }
        frontier = parents.clone();
        generations.push(parents);
    }
}


/// Only link to someone who is actually sharing this action in the live frame.
pub(crate) fn social_partner(frame: &bridge::Frame, resident: usize) -> Option<(&'static str, usize)> {
    let pose = frame.poses.get(resident)?;
    let label = match pose.act {
        Act::Talk => "Talking with",
        Act::Assist => "Sharing a favor with",
        Act::Personal if pose.exercise == Some(sim_core::exercise::Exercise::Run) => "Running with",
        _ => return None,
    };
    let partner = pose.partner.filter(|&other| other != resident)?;
    let other = frame.poses.get(partner)?;
    (pose.room == other.room
        && other.partner == Some(resident)
        && pose.act == other.act
        && pose.start <= frame.minute
        && frame.minute < pose.end.min(other.end)
        && other.start <= frame.minute)
        .then_some((label, partner))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConversationTopic {
    Talk,
    Food,
    Weather,
    Work,
    News,
    Plans,
    Favor,
}

impl ConversationTopic {
    fn label(self) -> &'static str {
        match self {
            Self::Talk => "Conversation",
            Self::Food => "Café service",
            Self::Weather => "Weather bulletin",
            Self::Work => "Work",
            Self::News => "Shared news",
            Self::Plans => "Pastime suggestion",
            Self::Favor => "Favor",
        }
    }

    fn draw(self, painter: &egui::Painter, at: Pos2, color: C) {
        let stroke = egui::Stroke::new(1.5_f32, color);
        let point = |x, y| at + egui::vec2(x, y);
        let line = |points: &[(f32, f32)]| {
            painter.add(egui::Shape::line(
                points.iter().map(|&(x, y)| point(x, y)).collect(),
                stroke,
            ));
        };
        match self {
            Self::Talk => {
                for x in [-4., 0., 4.] {
                    painter.circle_filled(point(x, 0.), 1., color);
                }
            }
            Self::Food => {
                line(&[(-5., -4.), (-2., 2.), (2., 2.), (5., -4.), (-5., -4.)]);
                line(&[(-3., 5.), (3., 5.)]);
            }
            Self::Weather => {
                line(&[
                    (-6., 2.),
                    (-5., -1.),
                    (-3., -1.),
                    (-1., -5.),
                    (2., -5.),
                    (4., -1.),
                    (6., 0.),
                    (5., 3.),
                    (-5., 3.),
                    (-6., 2.),
                ]);
            }
            Self::Work => {
                line(&[
                    (-5., 5.),
                    (2., -2.),
                    (0., -4.),
                    (2., -6.),
                    (6., -2.),
                    (4., 0.),
                    (2., -2.),
                ]);
            }
            Self::News => {
                line(&[(-5., 5.), (-5., -5.), (5., -5.), (5., 5.), (-5., 5.)]);
                line(&[(-2., -1.), (2., -1.)]);
                line(&[(-2., 2.), (2., 2.)]);
            }
            Self::Plans => {
                line(&[
                    (-4., 5.),
                    (-4., -5.),
                    (5., -5.),
                    (2., -2.),
                    (5., 1.),
                    (-4., 1.),
                ]);
            }
            Self::Favor => {
                line(&[
                    (0., 5.),
                    (-5., 0.),
                    (-5., -3.),
                    (-2., -4.),
                    (0., -2.),
                    (2., -4.),
                    (5., -3.),
                    (5., 0.),
                    (0., 5.),
                ]);
            }
        }
    }
}

pub(crate) fn conversation_evidence(event: &sim_core::Event) -> Option<ConversationTopic> {
    use ConversationTopic::*;
    use sim_core::Payload;
    match &event.payload {
        Payload::Exchange { aid, intent, .. }
            if event.system == "social" && event.kind == "accepted" =>
        {
            Some(if aid.is_some() {
                Favor
            } else if matches!(
                intent.as_str(),
                "question" | "complain" | "appreciate" | "disagree"
            ) && event
                .detail
                .split_once(" about ")
                .is_some_and(|(_, task)| !task.is_empty())
            {
                Work
            } else {
                Talk
            })
        }
        Payload::Service { .. } if event.system == "social" && event.kind == "share" => Some(Food),
        Payload::Heard { channel: 2, .. } => Some(Weather),
        Payload::Tell { .. } | Payload::HarborAccount { .. } => Some(News),
        Payload::Pastime { .. } if event.kind == "suggested" => Some(Plans),
        _ => None,
    }
}

fn conversation_topic(
    frame: &bridge::Frame,
    i: usize,
    j: usize,
) -> (ConversationTopic, Option<u64>) {
    use ConversationTopic::*;
    let pose = &frame.poses[i];
    let records = || {
        frame.events.iter().filter(|e| {
            e.time == pose.start
                && e.room == pose.room
                && ((e.actor == i && e.peer == Some(j)) || (e.actor == j && e.peer == Some(i)))
        })
    };
    let Some(root) =
        records().find(|e| matches!(conversation_evidence(e), Some(Talk | Work | Favor)))
    else {
        return (Talk, None);
    };
    if conversation_evidence(root) == Some(Favor) {
        return (Favor, Some(root.id));
    }
    records()
        .find_map(|e| {
            let topic = conversation_evidence(e)?;
            // The spoken bulletin precedes acceptance in the same simulation minute.
            (e.parents.contains(&root.id) || (topic == Weather && e.id < root.id))
                .then_some((topic, Some(e.id)))
        })
        .unwrap_or((conversation_evidence(root).unwrap_or(Talk), Some(root.id)))
}

/// The spoken conversation `i` is in right now and its span on the clock:
/// the talk or favor shared with a partner, or the few minutes a resident
/// stands where they were just turned away.
pub(crate) fn live_words(frame: &bridge::Frame, i: usize) -> Option<(&sim_core::Event, u64, u64)> {
    let pose = frame.poses.get(i)?;
    if let Some((_, j)) = social_partner(frame, i) {
        let event = frame.events.iter().find(|e| {
            e.time == pose.start
                && e.room == pose.room
                && !e.said.is_empty()
                && matches!(e.kind.as_str(), "accepted" | "mutual interest" | "declined" | "first evening" | "confided" | "still friends" | "evening together" | "said sorry" | "met" | "birthday outing" | "buddy met" | "buddy reunion" | "new partners")
                && ((e.actor == i && e.peer == Some(j)) || (e.actor == j && e.peer == Some(i)))
        })?;
        return Some((event, pose.start, pose.end.min(frame.poses[j].end)));
    }
    // A supper invitation can happen across a doorstep. Only play the
    // exchange over their heads when the two are actually together.
    if matches!(pose.act, Act::Eat | Act::Wait | Act::Talk)
        && frame.minute < pose.start + 15
        && let Some(event) = frame.events.iter().find(|e| {
            e.actor == i && e.system == "welcome" && e.time == pose.start
                && !e.said.is_empty() && e.room == pose.room
                && e.peer.is_some_and(|j| frame.poses[j].room == pose.room)
        })
    {
        return Some((event, pose.start, pose.end.min(pose.start + 15)));
    }
    // A toast belongs to the table, even while both speakers are eating.
    // Draw it once, through the celebrant, and only while both are there.
    if let Some(table) = frame.birthday.as_ref()
        && table.held && table.celebrant == i
        && let Some(event) = frame.events.iter().rev().find(|e| {
            e.system == "birthday" && e.kind == "held" && !e.said.is_empty()
                && (e.time..e.time + 15).contains(&frame.minute)
                && e.said.iter().all(|line| {
                    let p = &frame.poses[line.who];
                    p.room == table.venue && matches!(p.act, Act::Wait | Act::Eat)
                })
        })
    {
        return Some((event, event.time, event.time + 15));
    }
    // A thought the observer whispered is muttered aloud for a few minutes.
    if let Some(event) = frame.events.iter().find(|e| {
        e.actor == i
            && e.system == "spirit"
            && e.kind != "meal"
            && !e.said.is_empty()
            && frame.minute < e.time + THOUGHT_MINUTES
            && frame.minute >= e.time
    }) {
        return Some((event, event.time, event.time + THOUGHT_MINUTES));
    }
    // Thanks to a cook, and the words over a bowl carried to someone, hang
    // over the two for a few minutes.
    if let Some(event) = frame.events.iter().find(|e| {
        e.actor == i
            && (e.system == "kitchen"
                || e.system == sim_core::angling::SYSTEM
                || (e.system == "meetup" && e.kind == "stood up")
                // What is said in class is heard while both are still in the room.
                || (e.system == sim_core::school::SYSTEM
                    && e.room == pose.room
                    && e.peer.is_some_and(|j| frame.poses.get(j).is_some_and(|p| p.room == pose.room))))
            && !e.said.is_empty()
            && frame.minute < e.time + THOUGHT_MINUTES
            && frame.minute >= e.time
    }) {
        return Some((event, event.time, event.time + THOUGHT_MINUTES));
    }
    // A call at the dice cups, and what is said over a turn at the range:
    // the newest one, until the next round is under way.
    if let Some(event) = frame.events.iter().rev().find(|e| {
        e.actor == i
            && (e.system == sim_core::cups::OFFER || e.system == sim_core::target_range::OFFER)
            && !e.said.is_empty()
            && frame.minute < e.time + GAME_WORDS_MINUTES
            && frame.minute >= e.time
    }) {
        return Some((event, event.time, event.time + GAME_WORDS_MINUTES));
    }
    if pose.act != Act::Wait || frame.minute >= pose.end {
        return None;
    }
    let event = frame.events.iter().find(|e| {
        e.actor == i
            && e.time == pose.start
            && e.system == "social"
            && e.kind == "declined"
            && !e.said.is_empty()
    })?;
    Some((event, pose.start, pose.end))
}

/// How long a whispered thought stays over the head of the one who had it.
const THOUGHT_MINUTES: u64 = 6;

/// How long the words over a game's turn stay up.
const GAME_WORDS_MINUTES: u64 = 3;

/// Seconds a spoken line stays up when the island runs slowly enough to
/// read along, and the quiet before the exchange is shown again.
pub(crate) const LINE_SECONDS: f64 = 4.5;
const QUIET_SECONDS: f64 = 14.;

/// Which of a conversation's `lines` is being said. At reading speeds the
/// lines play in real time from when the conversation first came into view
/// (`heard_for` seconds ago), then rest and repeat for as long as the two
/// stand together. At faster speeds they are spread over the talk itself.
pub(crate) fn line_now(
    lines: usize,
    speed: u32,
    minute: u64,
    start: u64,
    end: u64,
    heard_for: f64,
) -> Option<usize> {
    if lines == 0 {
        return None;
    }
    if speed > 40 {
        let span = end.saturating_sub(start).max(1);
        let at = minute.saturating_sub(start).min(span - 1);
        return Some((at * lines as u64 / span) as usize);
    }
    let cycle = lines as f64 * LINE_SECONDS + QUIET_SECONDS;
    let at = (heard_for.max(0.) % cycle / LINE_SECONDS) as usize;
    (at < lines).then_some(at)
}

// Let actors follow the actual line on screen. A followed pair and people
// in passing have different clocks, and finished lines can linger for ages.
#[derive(Clone, Default)]
struct Delivery {
    line: (u64, usize),
    start: f64,
    last: f64,
    duration: f64,
    tone: crate::cast::acting::Tone,
    to: Option<usize>,
}

/// Who is saying a line to this resident, and when it was last drawn.
#[derive(Clone, Copy)]
struct Heard {
    from: usize,
    last: f64,
}

fn mark_line(ctx: &egui::Context, event: u64, at: usize, line: &sim_core::Line, partner: Option<usize>) {
    let now = ctx.input(|input| input.time);
    ctx.data_mut(|data| {
        // A fast handoff can arrive within the previous speaker's frame
        // tolerance. The faded bubble is no longer being said.
        if let Some(other) = partner.filter(|&id| id != line.who) {
            data.remove::<Delivery>(egui::Id::new(("delivery", other)));
        }
        let key = egui::Id::new(("delivery", line.who));
        let cue = data.get_temp_mut_or_default::<Delivery>(key);
        if cue.line != (event, at) || now - cue.last > 1. || cue.duration == 0. {
            cue.line = (event, at);
            cue.start = now;
            cue.duration = (line.text.chars().count() as f64 * 0.065).clamp(0.55, LINE_SECONDS - 0.25);
            cue.tone = crate::cast::acting::tone(&line.text);
        }
        cue.last = now;
        cue.to = partner.filter(|&id| id != line.who);
        if let Some(other) = cue.to {
            data.insert_temp(egui::Id::new(("heard", other)), Heard { from: line.who, last: now });
        }
    });
}

/// The place of `who` in the line on screen: saying it, having said it, or
/// hearing it from `partner` or from whoever is speaking to them.
pub(crate) fn line_act(
    ctx: &egui::Context,
    who: usize,
    partner: Option<usize>,
) -> Option<crate::cast::acting::Cue> {
    use crate::cast::acting::{Cue, Part};
    let now = ctx.input(|input| input.time);
    let live = |id: usize| {
        ctx.data(|data| data.get_temp::<Delivery>(egui::Id::new(("delivery", id))))
            .filter(|cue| cue.duration > 0. && (0. ..0.25).contains(&(now - cue.last)))
    };
    if let Some(cue) = live(who) {
        let age = now - cue.start;
        let part = if age < cue.duration { Part::Speaking } else { Part::Spoke };
        return Some(Cue { part, tone: cue.tone, age: age as f32, with: cue.to.or(partner) });
    }
    let from = ctx
        .data(|data| data.get_temp::<Heard>(egui::Id::new(("heard", who))))
        .filter(|heard| (0. ..0.25).contains(&(now - heard.last)))
        .map(|heard| heard.from)
        .or(partner)?;
    let cue = live(from)?;
    Some(Cue { part: Part::Hearing, tone: cue.tone, age: (now - cue.start) as f32, with: Some(from) })
}

/// Whether a line of `who` is up on screen, and if so whether they are
/// still saying it. Holds for a moment past the last frame that drew it, so
/// a system that runs before the interface this frame still sees it.
pub(crate) fn line_cue(ctx: &egui::Context, who: usize) -> Option<bool> {
    let now = ctx.input(|input| input.time);
    let cue = ctx.data(|data| data.get_temp::<Delivery>(egui::Id::new(("delivery", who))))?;
    (cue.duration > 0. && (0. ..0.25).contains(&(now - cue.last))).then(|| now - cue.start < cue.duration)
}

#[test]
fn delivery_stops_on_a_lingering_line_and_switches_speakers() {
    let ctx = egui::Context::default();
    for (now, at, who, expected) in [(0., 0, 1, true), (0.1, 1, 2, true), (0.8, 1, 2, false)] {
        let _ = ctx.run(egui::RawInput { time: Some(now), ..Default::default() }, |ctx| {
            if now == 0.1 {
                // Animation sampled before this frame's UI.
                assert_eq!(line_cue(ctx, 1), Some(true));
            }
            let line = sim_core::Line { who, text: "Hello".into() };
            mark_line(ctx, 7, at, &line, Some(3 - who));
            assert_eq!(line_cue(ctx, 3 - who), None);
            assert_eq!(line_cue(ctx, who), Some(expected));
            // The body knows more than the mouth: who listens, and to what.
            use crate::cast::acting::{Part, Tone};
            let said = line_act(ctx, who, None).unwrap();
            assert_eq!(said.part == Part::Speaking, expected);
            assert_eq!((said.tone, said.with), (Tone::Greet, Some(3 - who)));
            let heard = line_act(ctx, 3 - who, None).unwrap();
            assert_eq!((heard.part, heard.with), (Part::Hearing, Some(who)));
        });
    }
}

#[test]
fn a_line_on_screen_gives_both_bodies_its_feeling() {
    use crate::cast::acting::{Part, Tone, pose};
    let ctx = egui::Context::default();
    let line = sim_core::Line { who: 4, text: "I was out of line, Hana. I'm sorry.".into() };
    for now in [0., 0.2, 0.4, 0.6, 0.8] {
        let _ = ctx.run(egui::RawInput { time: Some(now), ..Default::default() }, |ctx| {
            // Nobody is paired by the simulation: the line itself says who hears it.
            mark_line(ctx, 9, 0, &line, Some(7));
        });
    }
    let _ = ctx.run(egui::RawInput { time: Some(0.9), ..Default::default() }, |ctx| {
        let said = line_act(ctx, 4, None).unwrap();
        assert_eq!((said.part, said.tone, said.with), (Part::Speaking, Tone::Sorry, Some(7)));
        let heard = line_act(ctx, 7, None).unwrap();
        assert_eq!((heard.part, heard.tone, heard.with), (Part::Hearing, Tone::Sorry, Some(4)));
        // The speaker's head is bowed well below the listener's.
        assert!(pose(said, 4, 0.).nod > pose(heard, 7, 0.).nod + 0.2);
        assert_eq!(line_act(ctx, 5, None), None);
    });
    // Once the words are gone nobody is left holding the pose.
    let _ = ctx.run(egui::RawInput { time: Some(2.), ..Default::default() }, |ctx| {
        assert_eq!(line_act(ctx, 4, Some(7)), None);
        assert_eq!(line_act(ctx, 7, Some(4)), None);
    });
}

/// Draw what the pair around `event` is saying. True once a bubble is up.
#[allow(clippy::too_many_arguments)]
fn speak(
    ctx: &egui::Context,
    painter: &egui::Painter,
    (data, frame): (&sim_core::Content, &bridge::Frame),
    positions: &[Option<Pos2>],
    (event, start, end): (&sim_core::Event, u64, u64),
    placed: &mut Vec<egui::Rect>,
    click: Option<Pos2>,
) -> (bool, bool) {
    let now = ctx.input(|input| input.time);
    let first_heard = ctx.data_mut(|data| {
        *data.get_temp_mut_or_insert_with(egui::Id::new(("spoken", event.id)), || now)
    });
    let Some(at) = line_now(
        event.said.len(),
        frame.speed,
        frame.minute,
        start,
        end,
        now - first_heard,
    ) else {
        return (false, false);
    };
    let line = &event.said[at];
    // The words are for the other person in the event even when the
    // simulation has not paired them, as with someone called to in passing.
    let other = if line.who == event.actor { event.peer } else { Some(event.actor) };
    let heads: Vec<_> = [Some(line.who), other]
        .into_iter()
        .flatten()
        .filter_map(|who| positions.get(who).copied().flatten().map(|head| (who, head)))
        .collect();
    if heads.first().is_none_or(|(who, head)| *who != line.who || !painter.clip_rect().contains(*head)) {
        return (false, false);
    }
    let said = voices::of_event(data, &event.said[..=at]);
    let Some(rect) = voices::stack(ctx, painter, event.id, &said, &heads, voices::PASSING, 1., Some(placed)) else {
        return (false, false);
    };
    mark_line(ctx, event.id, at, line, frame.poses[line.who].partner.or(other));
    (true, click.is_some_and(|p| rect.contains(p)))
}

fn conversation_cues(
    ctx: &egui::Context,
    painter: &egui::Painter,
    view: &View,
    feed: &Feed,
    figures: &Query<(&crate::scene::Figure, &GlobalTransform, &Visibility)>,
    project: impl Fn(Vec3) -> Option<Pos2>,
    click: Option<Pos2>,
    placed: &mut Vec<egui::Rect>,
) -> Option<(usize, Option<u64>)> {
    if !view.conversation_cues || view.atlas || view.span > 160. {
        return None;
    }
    let frame = &feed.view;
    // The player is stepping through these lines in the scene.
    if frame.whisper.watching.is_some_and(|id| frame.whisper.told.iter()
        .any(|t| t.serial == id && !t.said.is_empty())) {
        return None;
    }
    if frame.speed > 100 && cue_subject(view, frame).is_none() {
        return None;
    }
    let mut positions = vec![None; frame.poses.len()];
    for (figure, transform, visibility) in figures {
        if *visibility != Visibility::Hidden {
            // Just over the actual head, so a close shot keeps the words in frame.
            let top = figure_top(&feed.data, figure.0) + 0.12;
            positions[figure.0] = project(transform.translation() + Vec3::Y * top);
        }
    }
    spoken_cues(ctx, painter, view, feed, &positions, click, placed)
}

/// How tall a resident's model stands.
fn figure_top(d: &sim_core::Content, who: usize) -> f32 {
    let person = &d.people[who];
    let kind = crate::figure::resident_kind(d, person);
    crate::cast::design_for(person, kind).map_or(1.9, |(design, scale)| design.top * scale)
}

/// The resident whose conversation the player is with: the one followed or
/// inspected, or someone talking in the room being looked into.
fn cue_subject(view: &View, frame: &bridge::Frame) -> Option<usize> {
    let talking_in = |room: usize| {
        (0..frame.poses.len()).find(|&i| {
            frame.poses[i].room == room && social_partner(frame, i).is_some() && live_words(frame, i).is_some()
        })
    };
    if view.follow {
        Some(view.selected)
    } else if view.inspect {
        match view.peek {
            Some(finder::Target::Resident(i)) => Some(i),
            Some(finder::Target::Place(room)) => talking_in(room),
            None if view.ferry.is_some() => None,
            None => view.room.map_or(Some(view.selected), talking_in),
        }
    } else {
        None
    }
}

/// The words of every pair in view, given where each head is on screen.
fn spoken_cues(
    ctx: &egui::Context,
    painter: &egui::Painter,
    view: &View,
    feed: &Feed,
    positions: &[Option<Pos2>],
    click: Option<Pos2>,
    placed: &mut Vec<egui::Rect>,
) -> Option<(usize, Option<u64>)> {
    let frame = &feed.view;
    let priority = cue_subject(view, frame);
    let fast = frame.speed > 100;
    let mut hit = None;
    // The pair the player is with: one card with every line from the first,
    // which stays a little after they part.
    let now = ctx.input(|input| input.time);
    let card_visible = priority.is_some_and(|who| {
        let Some((heard, said)) =
            talk::memory(ctx, |m| m.showing(who, frame.speed, frame.minute, now).map(|(h, n)| (h.clone(), n)))
        else {
            return false;
        };
        let near = social_partner(frame, who).is_some_and(|(_, j)| j == heard.with);
        let heads: Vec<_> = [Some(who), near.then_some(heard.with)]
            .into_iter()
            .flatten()
            .filter_map(|p| positions.get(p).copied().flatten().map(|head| (p, head)))
            .collect();
        // A speaker cropped by a close shot still has the words: with no
        // head in the picture they rest in the lower third.
        let lines = voices::of_event(&feed.data, &heard.said[..said.min(heard.said.len())]);
        let visible =
            voices::stack(ctx, painter, heard.event, &lines, &heads, voices::NEAR, 1., Some(placed)).is_some();
        if visible && near && said > 0 {
            let line = &heard.said[said - 1];
            mark_line(ctx, heard.event, said - 1, line, frame.poses[line.who].partner);
        }
        visible
    });
    // Give the reader the whole exchange, including the last few seconds
    // after the pair part. Ambient speech and errands resume with the card gone.
    if card_visible {
        return None;
    }
    let others = (0..positions.len()).filter(|&i| Some(i) != priority);
    for i in priority.into_iter().chain(others) {
        let Some((_, j)) = social_partner(frame, i) else {
            continue;
        };
        let preferred = Some(i) == priority;
        if !preferred && (Some(j) == priority || i > j || fast) {
            continue;
        }
        let (Some(a), Some(b)) = (positions[i], positions[j]) else {
            continue;
        };
        // Close shots put partners far apart on screen. Trust the ground.
        if a.distance(b) > 110. && crate::location(feed, i).distance(crate::location(feed, j)) > 6. {
            continue;
        }
        let (topic, source) = conversation_topic(frame, i, j);
        if let Some(words) = live_words(frame, i) {
            let (spoken, clicked) = speak(ctx, painter, (&feed.data, frame), positions, words, placed, click);
            if clicked {
                hit = Some((i, Some(words.0.id)));
            }
            if spoken {
                if placed.len() >= if fast { 2 } else { 8 } {
                    break;
                }
                continue;
            }
        }
        let at = a.lerp(b, 0.5) - egui::vec2(0., 12.);
        let rect = egui::Rect::from_center_size(at, egui::vec2(22., 18.));
        if !painter.clip_rect().contains_rect(rect)
            || placed.iter().any(|other| other.expand(6.).intersects(rect))
        {
            continue;
        }
        let pose = &frame.poses[i];
        let other = &frame.poses[j];
        let elapsed = frame.minute - pose.start.max(other.start);
        let left = pose.end.min(other.end) - frame.minute;
        let opacity = ((elapsed + 1).min(left) as f32 / 3.).min(1.);
        painter.rect_filled(rect, 6., theme::PANEL.gamma_multiply(opacity));
        topic.draw(painter, at, MINT.gamma_multiply(opacity));
        placed.push(rect);
        if ctx
            .input(|input| input.pointer.hover_pos())
            .is_some_and(|p| rect.contains(p))
        {
            egui::Tooltip::always_open(
                ctx.clone(),
                egui::LayerId::background(),
                egui::Id::new(("talk cue", i, j)),
                egui::PopupAnchor::Pointer,
            )
            .show(|ui| {
                ui.label(format!(
                    "{} · {} and {}",
                    topic.label(),
                    feed.data.people[i].name,
                    feed.data.people[j].name
                ));
            });
        }
        if click.is_some_and(|p| rect.contains(p)) {
            hit = Some((i, source));
        }
        if placed.len() >= if fast { 1 } else { 8 } {
            break;
        }
    }
    // Someone walking a bowl over to another, or keeping a plan to meet
    // someone, says so above their head.
    if !fast {
        for (i, pose) in frame.poses.iter().enumerate() {
            let errand = match (pose.carrying_for, pose.meeting) {
                (Some((to, held)), _) => Some((to, if held { 0 } else { 1 })),
                (None, Some((with, waiting))) => Some((with, if waiting { 2 } else { 3 })),
                _ => None,
            };
            let (Some((to, what)), Some(head)) = (errand, positions[i]) else {
                continue;
            };
            let Some(person) = feed.data.people.get(to) else {
                continue;
            };
            let first = person.name.split(' ').next().unwrap_or(&person.name);
            let text = match what {
                0 => format!("Taking {first} something to eat"),
                1 => format!("Fetching {first} something to eat"),
                2 => format!("Waiting for {first}"),
                _ => format!("Off to meet {first}"),
            };
            let ink = theme::LAMP;
            let galley = painter.layout_no_wrap(text, FontId::proportional(12.5), ink);
            let rect = egui::Rect::from_center_size(
                head - egui::vec2(0., 10. + galley.size().y / 2.),
                galley.size() + egui::vec2(12., 6.),
            );
            if !painter.clip_rect().contains_rect(rect)
                || placed.iter().any(|other| other.expand(3.).intersects(rect))
            {
                continue;
            }
            painter.rect_filled(rect, 6., theme::scrim(220));
            painter.galley(rect.min + egui::vec2(6., 3.), galley, ink);
            placed.push(rect);
            if click.is_some_and(|p| rect.contains(p)) {
                hit = Some((i, None));
            }
        }
    }
    // Someone just turned away still has the refusal hanging over them.
    if !fast {
        for i in 0..positions.len() {
            if placed.len() >= 8 {
                break;
            }
            if positions[i].is_some()
                && social_partner(frame, i).is_none()
                && let Some(words) = live_words(frame, i)
                && speak(ctx, painter, (&feed.data, frame), positions, words, placed, click).1
            {
                hit = Some((i, Some(words.0.id)));
            }
        }
    }
    hit
}


/// Further than this, the camera jumps to a new subject instead of easing
/// across the island, which would leave it short of the subject for seconds.
pub(crate) const JUMP_DISTANCE: f32 = 1800.;

pub(crate) fn focus(v: &mut View, p: Vec3, z: f32) {
    v.embodiment = None;
    v.follow = false;
    v.aim = p;
    v.zoom = z;
    if v.focus.distance(p) > JUMP_DISTANCE {
        v.focus = p
    }
}
pub(crate) fn open_room(v: &mut View, feed: &Feed, room: usize, span: Option<f32>) {
    crate::navigation::change_camera(v, |v| show_room(v, feed, room, span));
}

pub(crate) fn show_room(v: &mut View, feed: &Feed, room: usize, span: Option<f32>) {
    if room >= feed.data.rooms.len() {
        return;
    }
    v.ferry = None;
    crate::navigation::open_interior(v, &feed.data, room);
    v.room = Some(room);
    v.peek = None;
    v.peek_ferry = None;
    v.inspect = true;
    v.follow = false;
    if let Some(span) = span {
        focus(v, room_cutaway::room_aim(&feed.data, room), span);
    }
}


fn time_of_day(minute: u64) -> String {
    format!("{:02}:{:02}", minute / 60 % 24, minute % 60)
}

pub(crate) fn calendar(minute: u64) -> String {
    let mut year = 2410;
    let mut day = minute / crate::chronicle::DAY;
    let sim_day = crate::chronicle::day_number(day);
    loop {
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let days = 365 + u64::from(leap);
        if day >= days {
            year += 1;
            day -= days;
            continue;
        }
        for (m, len) in [
            31,
            28 + u64::from(leap),
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ]
        .iter()
        .enumerate()
        {
            if day < *len {
                let month = m + 1;
                let season = match month {
                    3..=5 => "spring",
                    6..=8 => "summer",
                    9..=11 => "autumn",
                    _ => "winter",
                };
                return format!(
                    "{year}-{month:02}-{:02} {} · day {sim_day} · {season}",
                    day + 1,
                    time_of_day(minute)
                );
            }
            day -= len;
        }
    }
}
/// Every keyboard and mouse control, as (key, meaning) pairs: View > Controls
/// shows them and the README lists the same rows. Keys are read in `control`,
/// `capture` (main.rs).
pub const SHORTCUTS: &[(&str, &str)] = &[
    ("T", "Pause or resume the island"),
    (
        "Escape",
        "Let go of what is followed or inspected; otherwise pause and open the quick menu",
    ),
    ("Right arrow", "Step one minute"),
    (
        "1 to 9",
        "Set the speed (1×, 5×, 10×, 50×, 100×, 200×, 500×, 1000×, max)",
    ),
    ("F", "Follow and inspect the selected resident"),
    ("M", "Open the island overview or Return"),
    ("K", "Open or close the island wiki"),
    ("Backspace", "Return to the previous view or panel"),
    ("Shift+Backspace", "Go forward after returning to a previous view"),
    ("Ctrl/⌘+F", "Find a resident or place"),
    ("WASD", "Pan the camera"),
    ("Middle-drag", "Pan the camera with the mouse"),
    ("Shift + middle-drag", "Orbit around the centre of the view"),
    ("Q/E", "Orbit the camera"),
    ("Up/Down arrows", "Tilt the camera"),
    ("Mouse wheel", "Zoom in and out"),
    ("Left click", "Inspect a resident or look inside a building"),
    ("Right click", "Choose between overlapping people and places outside flight"),
    ("R", "Reset the camera"),
    ("F5", "Save or load the island, including while driving"),
    ("F12", "Save a screenshot to target/"),
    (
        "C",
        "Free camera: fly the view yourself; C returns to the overhead map",
    ),
    (
        "In free camera",
        "WASD move, Space rises and Ctrl sinks (E/Q too), hold right mouse to look or press L to keep looking, Z and X (or [ and ]) step the flying speed down and up, the bars at the foot of the screen show and set it, the wheel sets any speed in between, Shift is faster while held, Escape opens the quick menu",
    ),
    (
        "P",
        "In free camera, save a photo of the island without the interface",
    ),
];

/// The "?" tooltip text: one control per line, keys lined up.
pub fn shortcut_help() -> String {
    let width = SHORTCUTS
        .iter()
        .map(|(k, _)| k.chars().count())
        .max()
        .unwrap_or(0);
    SHORTCUTS
        .iter()
        .map(|(key, meaning)| format!("{key:<width$}  {meaning}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Activity labels for residents whose destination or current work tells the story.
pub(crate) fn transit_activity(feed: &Feed, i: usize) -> Option<&'static str> {
    if let Some(activity) = feed.view.reach_power.repair_activity(i) {
        Some(activity)
    } else if let Some((sailing, _)) = feed.fleet.passenger(i) {
        Some(sailing.phase())
    } else {
        let pose = &feed.view.poses[i];
        if pose.springs_soak {
            return Some("Soaking to warm up at Hot Springs");
        }
        if pose.stove_rest {
            return Some("Warming up by the stove");
        }
        if pose.warming_up {
            return Some(if pose.act == Act::Travel {
                "Going to the café to warm up"
            } else {
                "Warming up at the café"
            });
        }
        pose.voyage
            .is_some_and(|v| v.underway())
            .then_some("Sailing")
    }
}

/// Read the focused resident's own side of each relationship. The other
/// person may disagree, so a click takes the reader to their own account.
/// What a whisper asked for, as the end of "you whispered ...".
fn whisper_aim(d: &sim_core::Content, t: &sim_core::whisper::Told) -> String {
    use sim_core::whisper::Nudge;
    let peer = d.people[t.peer].name.as_str();
    match t.nudge {
        Nudge::Visit => format!("a thought of {peer}"),
        Nudge::Help => format!("to lend {peer} a hand"),
        Nudge::Amends => format!("to make it up with {peer}"),
        Nudge::Feed => format!("to take {peer} something to eat"),
        Nudge::Yield => format!("to let {peer} have their bowl"),
    }
}

/// The observer's one way to touch the island: put a thought of someone in
/// this resident's head (`sim_core::whisper`), then read what came of it.
fn whisper_section(ui: &mut egui::Ui, v: &mut View, feed: &Feed, i: usize) {
    let (d, f) = (&feed.data, &feed.view);
    let w = &f.whisper;
    let name = d.people[i].name.as_str();
    let first = name.split(' ').next().unwrap_or(name);
    ui.strong(format!("Whisper to {first}"));
    let free = f.fishing.hand.is_none() && f.range.hand.is_none()
        && f.stove.hand.is_none() && f.cups.hand.is_none() && f.table_hand.is_none();
    if let Some(block) = &w.block {
        ui.weak(block);
    } else if w.choices.is_empty() {
        ui.weak(format!(
            "Nobody {first} knows is near enough just now for a thought of them to be any use."
        ));
    } else {
        ui.weak(format!(
            "Put a thought of someone in {first}'s head. {first} may act on it, or let it go."
        ));
        if free {
            theme::tick(ui, &mut v.watch_whispers, "Follow and pause at each turn")
                .on_hover_text("See the first reaction, then skip waiting and stop whenever something happens.");
        }
        for c in &w.choices {
            use sim_core::whisper::Nudge;
            let icon = match c.nudge {
                Nudge::Visit => Icon::Visit,
                Nudge::Help => Icon::Help,
                Nudge::Amends => Icon::Amends,
                Nudge::Feed => Icon::Meal,
                Nudge::Yield => Icon::Share,
            };
            if icons::button(ui, icon, &c.label).on_hover_text(&c.hint).clicked() {
                let _ = feed.input.try_send(Cmd::Whisper(i, c.nudge, c.peer, free && v.watch_whispers));
            }
        }
    }
    if let Some((who, note)) = &w.note
        && *who == i
    {
        ui.colored_label(GOLD, note);
    }
    for t in w.told.iter().rev().filter(|t| t.who == i).take(3) {
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "{} · you whispered {}",
                event_time(t.at, f.minute),
                whisper_aim(d, t)
            ));
            if ui.small_button("Go to them").clicked() {
                select(v, feed, t.peer);
            }
        });
        for (at, step) in &t.steps {
            ui.horizontal_wrapped(|ui| {
                ui.weak(time_of_day(*at));
                ui.label(step);
            });
        }
        observer::news::show_words(ui, d, &t.said);
        if t.open {
            ui.weak(format!("{first} is still carrying the thought."));
            if free && icons::button(ui, Icon::Eye, "Watch what happens").on_hover_text(
                "Follow through the wait and pause at the next development."
            ).clicked() {
                let _ = feed.input.try_send(Cmd::NextWhisper(t.serial, t.steps.len()));
            }
        }
    }
    // Someone who came looking for this resident because of a whisper.
    for t in w.told.iter().rev().filter(|t| t.peer == i && t.heeded).take(2) {
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            ui.weak(format!(
                "{} · you whispered to {} {}.",
                event_time(t.at, f.minute),
                d.people[t.who].name,
                whisper_aim(d, t).replace(name, "them")
            ));
            if ui.small_button("See what came of it").clicked() {
                select(v, feed, t.who);
            }
        });
    }
    ui.separator();
}

/// The plans this resident has made to meet someone: the one ahead in a
/// sentence, and the last few with what came of them on demand.
fn plans_section(ui: &mut egui::Ui, v: &mut View, feed: &Feed) {
    use sim_core::meetup::End;
    let (d, f) = (&feed.data, &feed.view);
    if f.plans.ahead.is_none() && f.plans.mine.is_empty() {
        return;
    }
    let name = |who: usize| {
        d.people
            .get(who)
            .map_or("someone", |p| p.name.split(' ').next().unwrap_or(&p.name))
    };
    ui.strong("Plans");
    if let Some((line, with)) = &f.plans.ahead {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(GOLD, line);
            if ui.small_button(format!("Go to {}", name(*with))).clicked() {
                select(v, feed, *with);
            }
        });
    }
    for m in &f.plans.mine {
        let other = if m.who == f.focus.0 { m.with } else { m.who };
        let place = d.rooms.get(m.room).map_or("", |r| r.name.as_str());
        let how = match m.end {
            None => "still to come".to_string(),
            Some((_, End::Kept)) => "they met".to_string(),
            Some((_, End::StoodUp)) => match m.absent {
                Some((x, _)) if x == f.focus.0 => format!("{} did not go", name(x)),
                Some((x, _)) => format!("{} did not come", name(x)),
                None => "one did not come".to_string(),
            },
            Some((_, End::Neither)) => "neither went".to_string(),
            Some((_, End::Off)) => "called off".to_string(),
        };
        egui::CollapsingHeader::new(format!(
            "{} with {} at {place}: {how}",
            time_of_day(m.at),
            name(other)
        ))
        .id_salt(("plan to meet", m.serial))
        .show(ui, |ui| {
            for (at, step) in &m.steps {
                ui.horizontal_wrapped(|ui| {
                    ui.weak(time_of_day(*at));
                    ui.label(step);
                });
            }
            observer::news::show_words(ui, d, &m.said);
        });
    }
    ui.separator();
}

/// What food has to do with this resident lately: whose cooking they ate,
/// what they cooked, and where their catch ended up.
fn food_section(ui: &mut egui::Ui, v: &mut View, feed: &Feed) {
    let (d, f) = (&feed.data, &feed.view);
    if f.kitchen.mine.is_empty() && f.kitchen.runs.is_empty() {
        return;
    }
    ui.strong("Food");
    for (line, who) in &f.kitchen.mine {
        ui.horizontal_wrapped(|ui| {
            ui.label(line);
            if let Some(who) = *who
                && let Some(p) = d.people.get(who)
            {
                let first = p.name.split(' ').next().unwrap_or(&p.name);
                if ui.small_button(format!("Go to {first}")).clicked() {
                    select(v, feed, who);
                }
            }
        });
    }
    // A bowl carried to someone, or brought to this one: the whole of it
    // on demand, in order, with what was said.
    for run in &f.kitchen.runs {
        let name = |who: usize| {
            d.people
                .get(who)
                .map_or("someone", |p| p.name.split(' ').next().unwrap_or(&p.name))
        };
        let title = if run.who == f.focus.0 {
            format!("The meal taken to {}", name(run.to))
        } else {
            format!("The meal {} brought", name(run.who))
        };
        egui::CollapsingHeader::new(title)
            .id_salt(("bowl run", run.serial))
            .show(ui, |ui| {
                for (at, step) in &run.steps {
                    ui.horizontal_wrapped(|ui| {
                        ui.weak(time_of_day(*at));
                        ui.label(step);
                    });
                }
                observer::news::show_words(ui, d, &run.said);
            });
    }
    ui.separator();
}

/// Who this is, in at most four short lines: where they come from, what
/// they mean to do, what they cannot stand and what they have not forgotten.
fn life(p: &sim_core::Person) -> Vec<String> {
    let lower = |s: &str| {
        let mut c = s.chars();
        c.next().map_or(String::new(), |f| f.to_lowercase().chain(c).collect())
    };
    let sentence = |s: &str| format!("{}.", s.trim().trim_end_matches('.'));
    let mut lines = Vec::new();
    if !p.history.trim().is_empty() {
        lines.push(sentence(&p.history));
    }
    if !p.goal.trim().is_empty() {
        lines.push(sentence(&format!("Wants to {}", lower(p.goal.trim()))));
    }
    if !p.dislikes.trim().is_empty() {
        lines.push(sentence(&format!("Can’t stand {}", p.dislikes.trim())));
    }
    if !p.memory.trim().is_empty() {
        lines.push(sentence(&format!("Has not forgotten: {}", lower(p.memory.trim()))));
    }
    lines
}

/// What they are hoping for this month, how it is going and what set it
/// off; and the last wish of theirs the island granted.
fn wish(ui: &mut egui::Ui, d: &sim_core::Content, f: &bridge::Frame, i: usize) {
    use sim_core::wishes;
    if let Some(w) = f.wishes.get(i).and_then(Option::as_ref) {
        let mut line = format!("Hoping to {}.", wishes::words(d, i, w));
        if let Some(p) = wishes::progress(w) {
            line.push_str(&format!(" {p}."));
        }
        ui.label(line);
        if let Some((at, what)) = &w.origin {
            ui.weak(format!("It began on day {}: {}", at / 1440 + 1, what));
        }
        if w.want.pursuit().is_some_and(|p| p.playable()) {
            ui.weak("You can help: join them at it.");
        }
    }
    if let Some(g) = f.granted.iter().rev().find(|g| g.who == i) {
        let name = d.people[i].name.split(' ').next().unwrap_or_default();
        let ago = (f.minute / 1440).saturating_sub(g.at / 1440);
        let when = match ago {
            0 => "Today".to_string(),
            1 => "Yesterday".to_string(),
            _ => format!("On day {}", g.at / 1440 + 1),
        };
        ui.label(
            egui::RichText::new(format!("{when} {name} {}.", wishes::did(d, g)))
                .color(crate::theme::GLASS),
        );
    }
}

fn portrait(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch, i: usize) {
    let (d, f) = (&feed.data, &feed.view);
    let a = &f.focus.1;
    let p = &d.people[i];
    if let Some(reason) = why::decision_reason(d, i, a) {
        ui.label(reason);
    }
    for line in life(p) {
        ui.label(line);
    }
    wish(ui, d, f, i);
    let carried = d
        .items
        .iter()
        .zip(&a.inventory)
        .filter(|(_, s)| s.count > 0)
        .map(|(item, s)| {
            if s.count == 1 {
                item.name.clone()
            } else {
                format!("{} × {}", s.count, item.name)
            }
        })
        .collect::<Vec<_>>();
    if !carried.is_empty() {
        ui.label(format!("Carrying · {}", carried.join(", ")));
    }
    for (&item, &id) in &a.keepsakes {
        if a.inventory[item].count == 0 {
            continue;
        }
        let name = &d.items[item].name;
        let Some(event) = f.events.iter().find(|e| e.id == id) else {
            ui.weak(format!("{name} · earlier history unavailable"));
            continue;
        };
        let text = match event.payload {
            sim_core::Payload::Gift {
                giver,
                receiver,
                item: actual,
                ..
            } if receiver == i && actual == item => {
                format!("{name} · a gift from {}", d.people[giver].name)
            }
            sim_core::Payload::Errand { .. } if event.actor == i => {
                format!("{name} · found at {}", d.rooms[event.room].name)
            }
            _ => format!("{name} · see the earlier record"),
        };
        if ui.link(text).clicked() {
            watch.chronicle.open_page(crate::chronicle::Page::Event(id));
        }
    }
    let mut links: Vec<_> = a
        .bonds
        .iter()
        .filter_map(|(&j, b)| {
            let (rank, feeling, event) = if let Some(rift) = &b.rift {
                (
                    6,
                    if rift.blame == i {
                        "Blames themself for the quarrel with"
                    } else {
                        "Still upset with"
                    },
                    rift.event,
                )
            } else if b.feud.is_some() {
                (5, "Won’t sit with", b.cause)
            } else if b.romance.is_some_and(|r| r.mutual) {
                (4, "Has feelings for", b.cause)
            } else if b.amends_before_help.is_some() {
                (3, "Made peace with", b.amends_before_help?)
            } else if b.owed > 0 {
                (2, "Owes a favor to", b.favor_event.unwrap_or(b.cause))
            } else if let Some(event) = b.friends {
                (1, "Became friends with", event)
            } else {
                return None;
            };
            Some((f.poses[i].partner == Some(j), rank, event, j, feeling))
        })
        .collect();
    links.sort_unstable_by(|a, b| b.cmp(a));
    for (_, _, id, j, feeling) in links.into_iter().take(3) {
        ui.horizontal_wrapped(|ui| {
            ui.label(feeling);
            if ui.link(&d.people[j].name).clicked() {
                select(v, feed, j);
            }
        });
        if let Some(event) = f.events.iter().find(|e| e.id == id && id != 0) {
            ui.weak(observer::news::sentence(d, event, &f.vessels));
        } else if let Some((_, note)) = a.memories.iter().find(|(key, _)| *key == id && id != 0) {
            ui.weak(note);
        }
    }
    if ui
        .link("Read their diary")
        .on_hover_text("Where they went, what they chose and why, whom they met and what went wrong, day by day")
        .clicked()
    {
        watch.chronicle.open_life(i);
    }
    if !f.tales.of_person(i).is_empty() && ui.link("Read their stories").clicked() {
        watch
            .chronicle
            .open_page(crate::chronicle::Page::Stories(Some(i)));
    }
    ui.separator();
}

fn subject_line(v: &View, feed: &Feed, story_subject: Option<&str>) -> String {
    let (d, f) = (&feed.data, &feed.view);
    if let Some(id) = v.ferry {
        return match feed.fleet.live.get(&id) {
            Some(s) => format!("Ferry · {} · {} passengers", s.phase(), s.riders.len()),
            None => "Ferry".to_owned(),
        };
    }
    if let Some(room) = v.room.and_then(|id| d.rooms.get(id)) {
        return format!("{} · Place", room.name);
    }
    if let Some(subject) = story_subject.filter(|_| !v.follow) {
        return subject.to_owned();
    }
    if let (Some(person), Some(pose)) = (d.people.get(v.selected), f.poses.get(v.selected)) {
        let cooking = pose
            .chore
            .and_then(|id| d.chores.get(id))
            .filter(|chore| chore.kind == "cook")
            .and_then(|chore| chore.produces.first())
            .and_then(|output| d.items.get(output.item_id));
        let activity = if let Some(activity) = transit_activity(feed, v.selected) {
            activity.to_owned()
        } else if let Some(dish) = cooking {
            format!("Cooking {}", dish.name)
        } else if let Some(dish) = pose.eating.and_then(|id| d.items.get(id)) {
            format!("Eating {}", dish.name)
        } else {
            crate::activity::pastime(d, pose)
                .map_or_else(|| why::act_word(pose.act).to_owned(), |h| h.name.clone())
        };
        return format!(
            "{} · {}{}",
            person.name,
            activity,
            if v.follow { " · Camera locked" } else { "" }
        );
    }
    "Island · Free camera".into()
}

fn rate_text(n: u32) -> String {
    match n {
        0 => "Paused".into(),
        u32::MAX => "Max".into(),
        n => format!("{n}×"),
    }
}


pub(crate) fn toggle_overview(v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    if v.atlas {
        crate::navigation::back(v, feed, watch);
    } else {
        crate::navigation::jump(v, watch, |v, _| frame_overview(v, feed));
    }
}

/// Width of the dock beside the island map, in points.
pub(crate) const MAP_DOCK: f32 = 300.;

/// Where the map looks and how much it spans so everything between `min` and
/// `max` sits in the part of the window the dock leaves free. The span is
/// the height of the view; a window is taken as three wide to two high with
/// the dock over its right quarter.
fn overview_frame(min: Vec3, max: Vec3) -> (Vec3, f32) {
    const ASPECT: f32 = 1.5;
    const DOCK: f32 = 0.25;
    let extent = max - min;
    let span = (extent.z * 1.3).max(extent.x * 1.2 / (ASPECT * (1. - DOCK))).clamp(1600., 60000.);
    // East is to the right: look east of the middle so the middle shows
    // left of the dock.
    let aim = min.midpoint(max) + Vec3::X * span * ASPECT * DOCK / 2.;
    (aim, span)
}

pub(crate) fn frame_overview(v: &mut View, feed: &Feed) {
    let mut min = v.focus.with_y(0.);
    let mut max = min;
    for id in 0..feed.data.settlements.len() {
        let at = center(&feed.data.rooms[feed.data.center(id)]).with_y(0.);
        min = min.min(at);
        max = max.max(at);
    }
    for site in &feed.network.sites {
        let at = Vec3::new(site.at[0] as f32, 0., site.at[1] as f32);
        min = min.min(at);
        max = max.max(at);
    }
    let (aim, zoom) = overview_frame(min, max);
    v.aim = aim;
    v.zoom = zoom;
    v.tilt = 1.52;
    v.yaw = 0.;
    v.follow = false;
    v.atlas = true;
}


fn frame_settlement(
    v: &mut View,
    feed: &Feed,
    arrivals: Option<&crate::landmark::Arrivals>,
    id: usize,
) {
    if let Some((close, wide)) = arrivals.and_then(|a| a.0.get(id).copied().flatten()) {
        if close.framed(v) {
            wide.apply(v);
        } else {
            close.apply(v);
        }
    } else {
        let room = &feed.data.rooms[feed.data.center(id)];
        focus(v, center(room) + Vec3::new(150., 0., 110.), 915.);
    }
}

/// The five flying speeds as a row of rising bars: the chosen one and those
/// below it are lit, pale when the wheel left the speed between two steps.
/// Returns a step that was clicked.
fn flight_gears(ui: &mut egui::Ui, gear: usize, exact: bool) -> Option<usize> {
    let mut chosen = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 3.;
        for (index, (pace, name)) in crate::free_camera::GEARS.into_iter().enumerate() {
            let (rect, response) = ui.allocate_exact_size(egui::vec2(18., 26.), egui::Sense::click());
            let height = 8. + 4. * index as f32;
            let bar = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 2., rect.bottom() - 1. - height),
                egui::pos2(rect.right() - 2., rect.bottom() - 1.),
            );
            let ink = if response.hovered() {
                theme::BRIGHT
            } else if index > gear {
                theme::HOVER
            } else if exact {
                MINT
            } else {
                MINT.gamma_multiply(0.55)
            };
            ui.painter().rect_filled(bar, 2., ink);
            if response
                .on_hover_text(format!("{name}: {pace:.0} m/s"))
                .clicked()
            {
                chosen = Some(index);
            }
        }
    });
    chosen
}

fn free_camera_hint(ctx: &egui::Context, feed: &Feed, flight: &mut crate::free_camera::Flight) {
    let Some(fly) = flight.fly().copied() else { return };
    let height = fly.eye.y - crate::free_camera::floor(feed)(fly.eye.x, fly.eye.z);
    let pace = fly.pace(flight.boosted);
    let speed = if pace < 10. { format!("{pace:.1}") } else { format!("{pace:.0}") };
    let gear = fly.gear();
    let name = if flight.boosted {
        "Boost"
    } else if fly.in_gear() {
        crate::free_camera::GEARS[gear].1
    } else {
        "Fly"
    };
    let speed = format!("{name} {speed} m/s");
    if flight.speed_hint_left > 0. {
        // Painting directly keeps the hint out of pointer and scroll hit testing.
        let bounds = ctx.content_rect();
        let cursor = ctx.pointer_hover_pos().filter(|_| !flight.looking()).unwrap_or(bounds.center());
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, "flight speed".into()));
        let text = painter.layout_no_wrap(speed.clone(), FontId::proportional(16.), MINT);
        let rect = egui::Rect::from_min_size(cursor + egui::vec2(16., 20.), text.size());
        let limit = bounds.max - text.size() - egui::vec2(8., 8.);
        let rect = rect.translate(rect.min.min(limit) - rect.min);
        painter.rect_filled(rect.expand(6.), 5., theme::NIGHT);
        painter.galley(rect.min, text, MINT);
    }
    egui::Area::new("free camera hint".into())
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0., -14.))
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(chosen) = flight_gears(ui, gear, fly.in_gear()) {
                        flight.gear_request = Some(chosen);
                    }
                    ui.add_sized([104., 18.], egui::Label::new(RichText::new(speed).color(MINT).strong()))
                        .on_hover_text("Z slower, X faster (or [ and ]). The wheel sets any speed in between. Hold Shift to boost.");
                    ui.label(format!("{height:.1} m above ground"))
                        .on_hover_text(format!("Facing {:.0}°, pitch {:+.0}°", fly.yaw.rem_euclid(360.), fly.pitch));
                    ui.small(if flight.locked() {
                        "L releases pointer"
                    } else {
                        "Z slower · X faster · Shift boost · L mouse look"
                    }).on_hover_text("WASD move · Space up · Ctrl down · hold right mouse to look · Esc menu");
                    if ui.key("Photo (P)").on_hover_text("Save this view without the interface").clicked() {
                        flight.photo_request = true;
                    }
                    if let Some(path) = &flight.last_photo {
                        ui.label(RichText::new("Saved").color(GOLD)).on_hover_text(path);
                    }
                });
            });
        });
}

/// Keep film dialogue in the lower third, independent of which actor is
/// cropped or how many lines the reply wraps to. Leave room for the open
/// question beside it, or use the space above on a narrow screen.
fn subtitle_bounds(ctx: &egui::Context, question: Option<egui::Rect>) -> egui::Rect {
    let mut bounds = ctx.available_rect().shrink(10.);
    if let Some(card) = question {
        if bounds.right() - card.right() >= 240. || card.top() - bounds.top() < 130. {
            bounds.min.x = (card.right() + 10.).min(bounds.right() - 160.).max(bounds.left());
        } else {
            bounds.max.y = card.top() - 10.;
        }
    }
    bounds
}

/// A voice calling to the bot points to its source when that is in view.
fn story_caption(
    ctx: &egui::Context,
    name: &str,
    text: &str,
    head: Option<Pos2>,
) {
    let bounds = ctx.available_rect().shrink(10.);
    let painter = ctx.layer_painter(egui::LayerId::background()).with_clip_rect(bounds);
    let width = (bounds.width() - 24.).clamp(1., 410.);
    let title = painter.layout(name.to_owned(), FontId::proportional(15.), GOLD, width);
    let words = painter.layout(text.to_owned(), FontId::proportional(19.), theme::BRIGHT, width);
    let size = egui::vec2(title.size().x.max(words.size().x) + 24.,
        title.size().y + words.size().y + 18.);
    let anchor = head.filter(|p| bounds.contains(*p)).and_then(|p| {
        let y = p.y;
        (y - 14. - size.y >= bounds.top()).then_some(pos2(p.x, y - 14.))
    });
    let base = anchor.unwrap_or_else(|| bounds.center_bottom());
    let x = (base.x - size.x / 2.).max(bounds.left()).min(bounds.right() - size.x);
    let rect = egui::Rect::from_min_size(pos2(x, base.y - size.y), size);
    painter.rect_filled(rect, 9., theme::NIGHT);
    if let Some(tip) = anchor {
        let x = tip.x.clamp(rect.left() + 10., rect.right() - 10.);
        painter.add(egui::Shape::convex_polygon(
            vec![pos2(x - 7., tip.y), pos2(x + 7., tip.y), tip + egui::vec2(0., 10.)],
            theme::NIGHT, egui::Stroke::NONE,
        ));
    }
    let at = rect.min + egui::vec2(12., 8.);
    painter.galley(at + egui::vec2(0., title.size().y + 2.), words, theme::BRIGHT);
    painter.galley(at, title, GOLD);
}

#[test]
fn story_caption_stays_inside_the_shot() {
    let ctx = egui::Context::default();
    let screen = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(480., 360.));
    for head in [None, Some(pos2(20., 10.)), Some(pos2(465., 235.))] {
        let input = egui::RawInput { screen_rect: Some(screen), ..default() };
        let output = ctx.run(input, |ctx| {
            story_caption(ctx, "Ari", "Can you wait until the next boat gets in?", head);
        });
        let words = output.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text().starts_with("Can") => Some(t.visual_bounding_rect()),
            _ => None,
        }).unwrap();
        assert!(screen.contains_rect(words));
        if head.is_some_and(|p| p.y > 180.) {
            assert!(words.bottom() < 235.);
        } else {
            assert!(words.top() > screen.center().y);
        }
    }
}

fn watch_strip(
    ctx: &egui::Context,
    subject: &str,
    headline: &str,
    watch: &mut observer::Watch,
    v: &mut View,
    feed: &Feed,
) {
    egui::TopBottomPanel::bottom("watch subject and headline")
        .frame(
            egui::Frame::new()
                .fill(theme::NIGHT)
                .inner_margin(egui::Margin { left: 16, right: 16, top: 10, bottom: 11 }),
        )
        .show(ctx, |ui| {
            if feed.view.seek.is_some_and(|s| s.pursuit == sim_core::pursuits::Pursuit::FieldGame) {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(MINT, "Tango TV  /  Skipping to kickoff…");
                    if ui.key("Stop and pause here").clicked() {
                        let _ = feed.input.try_send(Cmd::Rate(0));
                    }
                });
                return;
            }
            if watch.auto && watch.soccer.is_some() {
                soccer::strip(ui, v, feed, watch);
                return;
            }
            // Who is on screen, large enough to read from across the room;
            // what is happening under it in lamp gold.
            let person = watch.story_person().or_else(|| (v.follow && v.ferry.is_none()).then_some(v.selected));
            ui.horizontal(|ui| {
                ui.colored_label(MINT, if feed.view.speed == 0 { "Tango TV  /  PAUSED" } else { "Tango TV  /  LIVE" });
                if feed.view.seek.is_none() {
                    screened::guide(ui, feed, v, watch, person);
                    let live = feed.view.field_game.as_ref().filter(|g| g.match_clock().is_some());
                    if let Some(game) = live {
                        if ui.key("Soccer live").clicked() {
                            watch.soccer(v, feed, game);
                            return;
                        }
                    } else if ui.key("Skip to soccer")
                        .on_hover_text("Run the island forward to kickoff and follow the ball at 1×").clicked()
                    {
                        watch.cinema = false;
                        v.join = false;
                        let _ = feed.input.try_send(Cmd::Seek(sim_core::pursuits::Pursuit::FieldGame));
                    }
                    if watch.auto {
                        if ui.key("Change story").on_hover_text("Another live story").clicked() {
                            watch.next_story();
                        }
                    } else if ui.key("Change story").on_hover_text("Back to live stories").clicked() {
                        watch.play_stories(v, feed);
                    }
                }
                ui.add(egui::Label::new(RichText::new(subject).size(19.).color(theme::BRIGHT)).truncate())
                    .on_hover_text(subject);
            });
            if feed.view.speed == 0 && feed.view.seek_failed == Some(sim_core::pursuits::Pursuit::FieldGame) {
                ui.colored_label(GOLD, format!("No match in {} days. Island paused.", crate::bridge::SEEK_DAYS));
            } else if watch.subtitle().is_none() && !headline.is_empty() {
                ui.label(theme::headline(headline));
            }
            // What came of the last thing pointed out to somebody.
            if let Some((_, line)) = pointing::latest(feed) {
                ui.colored_label(MINT, line);
            }
            if watch.cinema {
                ui.horizontal_wrapped(|ui| {
                    // One lit button: the thing worth doing now.
                    let offered = watch.habit_offer(ui, v, feed)
                        || pointing::offer(ui, v, feed, watch)
                        || join::offer(ui, v, feed, watch, watch.story_person());
                    let bot = !feed.view.salt_stops.is_empty();
                    if bot && !offered && ui.add(theme::primary("Drive delivery bot")).clicked() {
                        v.rover.requested = true;
                    }
                    if ui.key("Explore").clicked() {
                        watch.cinema = false;
                    }
                    if bot && offered && ui.key("Drive delivery bot").clicked() {
                        v.rover.requested = true;
                    }
                    if feed.view.speed == 0 && ui.key("Resume").clicked() {
                        let _ = feed.input.try_send(feed.view.pause_or_resume());
                    }
                    if watch.story_person().is_some() && ui.key("Stay with them").clicked() {
                        watch.stay(v, feed);
                        watch.cinema = false;
                    }
                    ui.weak("WASD or arrows for controls");
                });
                return;
            }
            if let Some(who) = watch
                .story_person()
                .or_else(|| v.follow.then_some(v.selected))
                && let Some(plate) = feed.view.poses.get(who).and_then(|pose| pose.plate)
                && plate.batch.is_some()
            {
                let story = sim_core::plate::plate_story(&feed.data, who, &plate);
                ui.colored_label(GOLD, story.care.unwrap_or(story.headline));
            }
            ui.horizontal_wrapped(|ui| {
                // One lit button: the thing worth doing now, here if these
                // people have something on, else wherever on the island.
                let trail = watch.habit_offer(ui, v, feed);
                if watch.auto
                    && !trail
                    && !(pointing::offer(ui, v, feed, watch) || join::offer(ui, v, feed, watch, person))
                    && !feed.view.salt_stops.is_empty()
                    && feed.view.seek.is_none()
                    && ui.add(theme::primary("Drive delivery bot"))
                        .on_hover_text("Take the wheel of your own little cooler: real errands for real people")
                        .clicked()
                {
                    v.rover.requested = true;
                }
                if watch.auto && feed.view.seek.is_none() && !v.join && v.reading_width == 0.
                    && v.menu.is_none() && ui.key("Hide controls").clicked()
                {
                    watch.cinema = true;
                }
                if let Some(who) = person {
                    if ui.key("Meet them").on_hover_text("Open their page: who they are and what they are doing").clicked() {
                        if watch.auto {
                            watch.stay(v, feed);
                        }
                        v.quiet_ui = false;
                        v.inspect = true;
                    }
                    if !feed.view.tales.of_person(who).is_empty()
                        && ui.key("Their stories").on_hover_text("What the Chronicle has told about them").clicked()
                    {
                        if watch.auto {
                            watch.stay(v, feed);
                        }
                        v.quiet_ui = false;
                        watch
                            .chronicle
                            .open_page(crate::chronicle::Page::Stories(Some(who)));
                    }
                }
            });
            watch.story_controls(ui, v, feed);
        });
}

/// The film camera's exchange: every line so far between the two actors,
/// or in the lower third when a close shot crops them.
fn film_dialogue(
    ctx: &egui::Context,
    watch: &observer::Watch,
    feed: &Feed,
    question: Option<egui::Rect>,
    head: impl Fn(usize) -> Option<Pos2>,
) {
    let bounds = subtitle_bounds(ctx, question);
    let painter = ctx.layer_painter(egui::LayerId::background()).with_clip_rect(bounds);
    let heads = |people: &[usize]| -> Vec<(usize, Pos2)> {
        people.iter().filter_map(|&who| head(who).map(|at| (who, at))).collect()
    };
    if let Some((event, at)) = watch.subtitle() {
        let line = &event.said[at];
        let partner = feed.view.poses[line.who].partner;
        let other = if line.who == event.actor { event.peer } else { Some(event.actor) };
        let mut said = voices::of_event(&feed.data, &event.said[..=at]);
        // Someone talking to an empty place: say whom the words are for.
        let note = watch.missed_note(feed).filter(|(who, ..)| *who == line.who);
        if let (Some((_, title, _)), Some(last)) = (&note, said.last_mut()) {
            last.name = title;
        }
        let people: Vec<usize> = [Some(line.who), partner.or(other)].into_iter().flatten().collect();
        voices::stack(ctx, &painter, event.id, &said, &heads(&people), voices::FILM, 1., None);
        mark_line(ctx, event.id, at, line, partner);
    } else if let Some((who, title, Some(text))) = watch.missed_note(feed) {
        let said = [voices::Voice { who, name: &title, text: &text }];
        voices::stack(ctx, &painter, ("missed", who), &said, &heads(&[who]), voices::FILM, 1., None);
    }
}

#[test]
#[ignore = "advances the full island to the opening shot"]
fn story_opening_strip() {
    use egui::{Event, PointerButton, Shape};

    let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), 5060);
    let mut v = View::default();
    let mut watch = observer::Watch::default();
    watch.play_stories(&mut v, &feed);
    watch.cinema = true;
    watch.direct(0., &feed, &mut v);
    let (event, at) = watch.subtitle().expect("opening conversation");
    assert_eq!(at, 0);
    let line = event.said[at].text.clone();
    let shot = watch.on_air(&feed).unwrap();
    let ctx = egui::Context::default();
    let mut draw = |events| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(800., 600.))),
            events,
            ..default()
        };
        ctx.run(input, |ctx| {
            let (headline, subject) = watch.compact_story(&feed, &v);
            watch_strip(ctx, &subject.unwrap(), &headline, &mut watch, &mut v, &feed);
            film_dialogue(ctx, &watch, &feed, None, |_| None);
        }).shapes.into_iter().filter_map(|s| match s.shape {
            Shape::Text(t) => Some((t.galley.text().to_owned(), t.visual_bounding_rect().center())),
            _ => None,
        }).collect::<std::collections::HashMap<_, _>>()
    };
    draw(vec![]);
    let strip = draw(vec![]);
    assert!((360. ..510.).contains(&strip[&line].y));
    assert!(strip.contains_key("TV guide") && strip.contains_key("Change story"));
    assert!(!strip.contains_key("Next story"));
    for (open, close) in [("Explore", "Hide controls"), ("Hide controls", "Explore")] {
        let pos = draw(vec![])[open];
        for pressed in [true, false] {
            draw(vec![Event::PointerMoved(pos), Event::PointerButton {
                pos, button: PointerButton::Primary, pressed, modifiers: default(),
            }]);
        }
        let after = draw(vec![]);
        assert!(after.contains_key(close), "{open} at {pos:?} should show {close}. {after:?}");
    }
    let pos = draw(vec![])["Drive delivery bot"];
    for pressed in [true, false] {
        draw(vec![Event::PointerMoved(pos), Event::PointerButton {
            pos, button: PointerButton::Primary, pressed, modifiers: default(),
        }]);
    }
    assert!(v.rover.requested);
    assert_eq!(watch.on_air(&feed).unwrap(), shot);
}

pub fn panel(
    mut contexts: EguiContexts,
    mut feed: ResMut<Feed>,
    mut view: ResMut<View>,
    mut watch: ResMut<observer::Watch>,
    mut asked: Option<ResMut<asked::Asked>>,
    camera: Single<(&Camera, &GlobalTransform), With<crate::scene::MainCam>>,
    arrivals: Option<Res<crate::landmark::Arrivals>>,
    falls: Option<Res<crate::falls::Sites>>,
    figures: Query<(&crate::scene::Figure, &GlobalTransform, &Visibility)>,
    geometry: scene_pick::Geometry,
    mut styled: Local<u8>,
    mut reading: Local<reading::Dock>,
    mut choices: Local<Option<crate::scene_pick::Choices>>,
    mut flight: ResMut<crate::free_camera::Flight>,
    mut screening: ResMut<crate::screening::Screening>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    if *styled == 0 {
        theme::apply(ctx);
        *styled = 1;
    }
    let v = &mut *view;
    if v.saves.open {
        crate::saves::show(ctx, v, &feed);
        return Ok(());
    }
    if let Some(told) = v.screen.take() {
        let now = ctx.input(|i| i.time);
        if screening.start(told, &mut feed, v, &mut watch, now) && flight.active() {
            flight.request = Some(false);
        }
    }
    let (cam, transform) = *camera;
    let project = |x: Vec3| {
        cam.world_to_viewport(transform, x)
            .ok()
            .map(|p| pos2(p.x, p.y))
    };
    let head = |who: usize| {
        let (_, transform, _) = figures.iter().find(|(f, _, shown)| {
            f.0 == who && **shown != Visibility::Hidden
        })?;
        project(transform.translation() + Vec3::Y * figure_top(&feed.data, who))
    };
    if let Some(cast) = screening.showing().map(|show| show.cast()) {
        // The head positions are read before the showing may change frames.
        let heads: Vec<(usize, Option<Pos2>)> = cast.into_iter().map(|who| (who, head(who))).collect();
        screened::show(ctx, &mut screening, &mut feed, v, &mut watch, |who| {
            heads.iter().find(|(id, _)| *id == who).and_then(|(_, at)| *at)
        });
        return Ok(());
    }
    if v.rover.rehearsed() {
        // A rehearsal at the wheel (`rehearse.rs`, `drive=` with `ui=1`)
        // shows the driver's strip as the driver has it.
        crate::rover::hud(ctx, &feed, &v.rover, project);
        return Ok(());
    }
    if v.rover.active {
        crate::rover::hud(ctx, &feed, &v.rover, project);
        // The mouse works the bot's arm wherever it is over the world.
        let over = ctx.is_pointer_over_area() || v.menu.is_some();
        let ray = ctx
            .pointer_hover_pos()
            .filter(|_| !over)
            .and_then(|at| cam.viewport_to_world(transform, Vec2::new(at.x, at.y)).ok());
        let (close, open, look, moved) = ctx.input(|i| {
            (i.pointer.primary_pressed(), i.pointer.secondary_pressed(), i.modifiers.alt, i.pointer.delta())
        });
        v.rover.point(ray, close && !over, open && !over, look, Vec2::new(moved.x, moved.y));
        if let Some((who, text)) = v.rover.caption(&feed) {
            // Out of the picture, say where the voice is coming from.
            let at = head(who).filter(|p| ctx.content_rect().shrink(24.).contains(*p));
            let name = &feed.data.people[who].name;
            let name = match at {
                Some(_) => name.clone(),
                None => format!("{name} · {}", v.rover.whereabouts(&feed, who)),
            };
            story_caption(ctx, &name, &text, at);
        }
        if let Some(asked) = asked.as_deref_mut() {
            asked::show(ctx, asked, v, &feed, &mut watch);
        }
        v.keyboard = ctx.wants_keyboard_input();
        return Ok(());
    }
    let cinema = watch.cinema && watch.auto && v.quiet_ui && !flight.active();
    if !cinema {
        egui::SidePanel::left("control rail")
            .exact_width(icons::RAIL + 14.)
            .resizable(false)
            .frame(egui::Frame::new().fill(theme::NIGHT).inner_margin(egui::Margin::symmetric(7, 8)))
            .show_separator_line(false)
            .show(ctx, |ui| {
                crate::console::plate(ui.painter(), ui.max_rect().expand2(egui::vec2(7., 8.)));
                // A short window scrolls the rail instead of losing its last buttons.
                egui::ScrollArea::vertical()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        toolbar::bar(ui, v, &feed, &mut watch, arrivals.as_deref(), &mut flight);
                        if let Some(asked) = asked.as_deref_mut() {
                            asked::rail(ui, asked);
                        }
                    });
            });
    }
    if flight.active() && v.embodiment.is_none() {
        free_camera_hint(ctx, &feed, &mut flight);
    }
    if v.quiet_ui && (watch.auto || v.follow) && !flight.active() {
        let (headline, story_subject) = watch.compact_story(&feed, v);
        watch_strip(
            ctx,
            &subject_line(v, &feed, story_subject.as_deref()),
            &headline,
            &mut watch,
            v,
            &feed,
        );
    }
    let heard_at = ctx.input(|input| input.time);
    talk::memory(ctx, |m| m.listen(&feed.view, heard_at));
    if let Some(asked) = asked.as_deref_mut() {
        asked::show(ctx, asked, v, &feed, &mut watch);
        if std::mem::take(&mut asked.fly) && !flight.active() {
            flight.request = Some(true);
        }
    }
    // Someone looking round for a regular who is not there says so, to
    // nobody (`observer::habit`), if the viewer is there to hear it.
    if !flight.active()
        && let Some((who, text, _)) = observer::habit::voice(&feed.view)
        && let Some(at) = head(who).filter(|p| ctx.content_rect().shrink(24.).contains(*p))
    {
        let name = feed.data.people[who].name.split_whitespace().next().unwrap_or("");
        // A followed resident's own tag sits at the head: speak above it.
        let at = if v.follow && v.selected == who { at - egui::vec2(0., 30.) } else { at };
        story_caption(ctx, name, text, Some(at));
    }
    if v.quiet_ui && watch.auto && !flight.active() {
        let question = asked.as_deref().and_then(|a| asked::question_rect(ctx, a));
        film_dialogue(ctx, &watch, &feed, question, head);
    }
    if cinema {
        v.pointer = ctx.is_pointer_over_area();
        v.keyboard = ctx.wants_keyboard_input();
        if v.pointer || !ctx.input(|i| i.pointer.primary_clicked()) {
            return Ok(());
        }
        // Let a click in the shot inspect the person or place immediately.
        watch.cinema = false;
    }
    join::found(v, &feed, &mut watch);
    whispered::follow(v, &feed, &mut watch);
    let overview_click = reading.show(ctx, v, &mut feed, &mut watch, arrivals.as_deref(), falls.as_deref(), project);
    if !flight.active() && feed.view.whisper.watching.is_none() {
        join::invitation(ctx, v, &feed, &mut watch, project);
    }
    whispered::scene(ctx, v, &feed, project, flight.active());
    pointing::scene(ctx, v, &feed, &mut watch, project, flight.active());
    crate::rod::bank(ctx, v, &feed, project);
    join::menu(ctx, v, &feed, &mut flight);
    replay::show(ctx, &feed, v, project);
    let d = &feed.data;
    let f = &feed.view;
    // The quick menu takes the pointer and the keys while it is open.
    v.pointer = ctx.is_pointer_over_area() || v.menu.is_some();
    v.keyboard = ctx.wants_keyboard_input() || v.menu.is_some();
    if let Some(menu) = choices.as_ref() {
        v.pointer = true;
        if flight.active() || !menu.show(ctx, v, &feed, &mut watch) {
            *choices = None;
        }
    }
    // While the bot is being directed, a click on the world is an order.
    let directing = crate::rover::direct(
        ctx, v, &feed, &watch, v.pointer || overview_click || flight.active(),
        |at| cam.viewport_to_world(transform, Vec2::new(at.x, at.y)).ok(),
        project,
    );
    let click = ctx.input(|i| {
        if !directing && !overview_click && !v.pointer && i.pointer.primary_clicked() {
            i.pointer.interact_pos()
        } else {
            None
        }
    });
    let painter = ctx
        .layer_painter(egui::LayerId::background())
        .with_clip_rect(ctx.available_rect());
    let cutaway_room = room_cutaway::framed_room(d, v, &f.poses);
    let flying = flight.active();
    let raw_project = project;
    let project = |at: Vec3| {
        let point = raw_project(at)?;
        if flying && (!painter.clip_rect().contains(point)
            || !scene_pick::in_sight(&feed, v, cutaway_room, transform.translation(), at))
        {
            return None;
        }
        Some(point)
    };
    let mut map_labels = map_labels::Labels::default();
    // The chart owns its labels and clicks, including when zoomed to street level.
    if v.atlas || overview_click {
        return Ok(());
    }
    let cue_hit = if watch.has_dialogue_scene() {
        None
    } else {
        conversation_cues(ctx, &painter, v, &feed, &figures, project, click, &mut map_labels.0)
    };
    let outage_hit = map_labels::outage(&painter, &feed, project, click, &mut map_labels);
    let town_hit = if !v.atlas && !flight.active() && v.span >= 650. {
        map_labels::settlements(&painter, &feed, &project, click, &mut map_labels)
    } else {
        None
    };
    let mut landmark_hit = None;
    if !v.atlas && !flight.active() && (90. ..1800.).contains(&v.span) {
        for room in ecosystem::place_names(&feed) {
            let r = &d.rooms[room];
            if let Some(at) = project(center(r))
                && let Some(badge) = map_labels.draw(&painter, at, &r.name, MINT)
                && click.is_some_and(|pt| badge.contains(pt))
            {
                landmark_hit = Some(room);
            }
        }
    }
    if !v.quiet_ui && v.span < 200. {
        for (point, names) in services::rider_labels(&feed) {
            if let Some(at) = project(point) {
                label(&painter, at, &names, theme::BRIGHT);
            }
        }
        for (figure, transform, visibility) in &figures {
            let i = figure.0;
            if *visibility != Visibility::Hidden
                && feed.service_arrivals.contains_key(&i)
                && services::rider_pose(&feed, i).is_none()
                && let Some(at) = project(transform.translation() + Vec3::Y * 3.)
            {
                label(&painter, at, &d.people[i].name, theme::BRIGHT);
            }
        }
    }
    // A place's routine status shows when the place is selected. Unasked,
    // a label over the island means something is out of the ordinary.
    let inn_asked = v.room.is_some_and(|room| {
        d.rooms[room].key == sim_core::inn::DESK || sim_core::inn::rooms(d).any(|r| r == room)
    });
    if v.span < 650. {
        let capacity: usize = sim_core::inn::rooms(d).map(|r| d.rooms[r].beds.len()).sum();
        let taken = f.inn_beds.iter().flatten().count();
        if capacity > 0
            && (inn_asked || taken >= capacity)
            && let Some(desk) = d.rooms.iter().find(|r| r.key == sim_core::inn::DESK)
            && let Some(at) = project(center(desk) + Vec3::Y * 9.)
        {
            let full = taken >= capacity;
            let status = if full {
                "Bakery Inn · Full".to_string()
            } else {
                format!("Bakery Inn · {} of {capacity} beds free", capacity - taken)
            };
            label(&painter, at, &status, if full { GOLD } else { MINT });
        }
        for room in sim_core::inn::rooms(d).filter(|_| inn_asked && v.span < 160.) {
            for slot in 0..d.rooms[room].beds.len() {
                if let Some(point) = d.guest_bed_pose(room, slot)
                    && let Some(at) = project(crate::world(point) + Vec3::Y * 2.)
                {
                    let guest = f.inn_beds.iter().position(|&bed| bed == Some((room, slot)));
                    let text = guest.map_or("Free", |i| d.people[i].name.as_str());
                    label(
                        &painter,
                        at,
                        text,
                        if guest.is_some() { GOLD } else { MINT },
                    );
                }
            }
        }

        for (figure, transform, visibility) in &figures {
            if *visibility != Visibility::Hidden
                && f.poses[figure.0].follows_sighting
                && let Some(at) = project(transform.translation() + Vec3::Y * 2.8)
            {
                label(&painter, at, "Following a wildlife tip", MINT);
            }
        }
    }
    let feeder_repair = crate::power::repair(f);
    let plant_normal = f.reach_power.supply() != 0
        && !f.reach_power.workshop_isolated()
        && f.reach_power.serving()
        && feeder_repair.is_none();
    if v.span < 300.
        && !plant_normal
        && let Some(at) = crate::power::plant(&feed).and_then(|p| project(p + Vec3::Y * 10.))
    {
        let (status, color) = if f.reach_power.supply() == 0 {
            ("Reserves exhausted", GOLD)
        } else if f.reach_power.workshop_isolated() {
            ("Workshop feeder isolated", GOLD)
        } else if !f.reach_power.serving() {
            ("Limited supply", GOLD)
        } else {
            ("Running", MINT)
        };
        label(
            &painter,
            at,
            &format!("{} · {status}", sim_core::power::NAME),
            color,
        );
        if let Some((worker, activity)) = feeder_repair {
            label(
                &painter,
                at + egui::vec2(0., 17.),
                &format!("{} · {activity}", d.people[worker].name),
                theme::BRIGHT,
            );
        }
    }
    if !v.quiet_ui && v.span < 125. {
        for ride in &f.road_rides {
            if let Some(i) = ride.rider
                && ride.refueling
                && f.poses[i].end.saturating_sub(f.minute) <= sim_core::REFUEL_MINUTES
                && let Some((at, _, _, _)) = crate::road_rides::rider(&feed, i)
                && let Some(at) = project(at + Vec3::Y * 2.4)
            {
                label(
                    &painter,
                    at,
                    &format!("{} · Refueling", d.people[i].name),
                    GOLD,
                );
            }
        }
    }
    if !v.quiet_ui
        && let Some(game) = f.field_game
        && v.span < 125.
        && let Some(at) = project(crate::field_game::pitch(d, game.room) + Vec3::new(0., 4., -13.))
    {
        let (summary, detail) = crate::field_game::caption(&feed, game);
        label(&painter, at - egui::vec2(0., 9.), &summary, GOLD);
        label(&painter, at + egui::vec2(0., 9.), &detail, theme::BRIGHT);
    }
    if !v.quiet_ui
        && let Some(ring) = f.ring
        && v.span < 125.
        && let Some(at) = project(crate::ring::middle(d, ring.room) + Vec3::new(0., 3.6, 0.))
    {
        let (summary, detail) = crate::ring::caption(&feed, ring);
        label(&painter, at - egui::vec2(0., 9.), &summary, GOLD);
        label(&painter, at + egui::vec2(0., 9.), &detail, theme::BRIGHT);
    }
    if !v.quiet_ui
        && v.span < 125.
        && let Some(game) = f.tug
        && let Some(site) = crate::tug::site(&feed)
        && let Some(at) = project(site.at + Vec3::Y * 3.6)
    {
        let (summary, detail) = crate::tug::caption(&feed, game);
        label(&painter, at - egui::vec2(0., 9.), &summary, GOLD);
        label(&painter, at + egui::vec2(0., 9.), &detail, theme::BRIGHT);
    }
    if !v.quiet_ui
        && v.span < 125.
        && let Some(game) = f.range_visit
        && let Some(at) = project(crate::target_range::point(d, game.room) + Vec3::Y * 3.4)
    {
        let (summary, detail) = crate::target_range::caption(d, game);
        label(&painter, at - egui::vec2(0., 9.), &summary, GOLD);
        label(&painter, at + egui::vec2(0., 9.), &detail, theme::BRIGHT);
        if let (Some(host), Some(guest)) = (game.players[0], game.players[1])
            && let Some(last) = crate::throwing::last_turn(
                [d.people[host].name.as_str(), d.people[guest].name.as_str()],
                &game,
            )
        {
            label(&painter, at + egui::vec2(0., 27.), &last, theme::BRIGHT);
        }
    }
    if let Some(game) = f.cups.game.as_ref()
        && v.span < 90.
        && cutaway_room == Some(game.room)
        && let Some(at) = project(
            center(&d.rooms[game.room])
                + crate::scene::facing(d, game.room)
                    * Vec3::new(crate::furniture::DICE_TABLE.x, 3.1, crate::furniture::DICE_TABLE.y),
        )
    {
        let (summary, detail) = crate::dice::caption(d, game);
        label(&painter, at - egui::vec2(0., 9.), &summary, GOLD);
        label(&painter, at + egui::vec2(0., 9.), &detail, theme::BRIGHT);
    }
    if let Some(game) = f.table_game
        && v.span < 90.
        && cutaway_room == Some(game.room)
        && let Some(at) = project(crate::table_game::point(d, game.room, Vec3::Y * 3.1))
    {
        let (summary, detail) = crate::table_game::caption(d, game);
        label(&painter, at - egui::vec2(0., 9.), &summary, GOLD);
        label(&painter, at + egui::vec2(0., 9.), &detail, theme::BRIGHT);
    }
    let home_cutaway = cutaway_room
        .filter(|_| v.span < 90.)
        .and_then(|room| room_cutaway::divided_home(d, room));
    if let Some((hall, annexes)) = &home_cutaway {
        for room in std::iter::once(*hall).chain(annexes.iter().copied()) {
            let name = if room == *hall {
                "Hall"
            } else {
                d.inner_room_name(room)
            };
            if let Some(at) = project(center(&d.rooms[room]) + Vec3::Y * 0.4) {
                label(&painter, at, name, theme::BRIGHT);
            }
            if let Some(at) = d
                .door(room)
                .and_then(|door| project(world(door) + Vec3::Y * 0.3))
            {
                let admits = d.can_enter(v.selected, room);
                let ink = if admits { MINT } else { GOLD };
                painter.circle_filled(at, 5., theme::scrim(230));
                if admits {
                    painter.circle_filled(at, 3., ink);
                } else {
                    painter.line_segment(
                        [at - egui::vec2(3., 0.), at + egui::vec2(3., 0.)],
                        (2., ink),
                    );
                }
            }
        }
    }
    let probe = click.or_else(|| ctx.pointer_hover_pos())
        .filter(|_| !v.pointer && !overview_click);
    let pointed_room = probe.filter(|_| v.span < 650.).and_then(|at| {
        let ray = cam.viewport_to_world(transform, Vec2::new(at.x, at.y)).ok()?;
        let (room, distance) = scene_pick::room(d, ray, v.upper(d), v.roofs, cutaway_room)?;
        if flying && (distance > scene_pick::FLIGHT_RANGE || !scene_pick::clear_ground(&feed, ray.origin, ray.get_point(distance))) {
            return None;
        }
        Some(room)
    });
    let room_hit = pointed_room.filter(|_| click.is_some());
    for (j, r) in d.rooms.iter().enumerate() {
        if r.z > 0. && !v.upper(d) {
            continue;
        }
        let p = center(r);
        let asked = v.room == Some(j);
        if asked {
            let corners = [(-1., -1.), (-1., 1.), (1., 1.), (1., -1.)]
                .into_iter()
                .filter_map(|(x, z)| {
                    raw_project(p + facing(d, j)
                        * Vec3::new(x * r.width as f32 / 2., 0., z * r.depth as f32 / 2.))
                })
                .collect::<Vec<_>>();
            if corners.len() == 4 {
                painter.add(egui::Shape::convex_polygon(corners, C::TRANSPARENT, (1.5, GOLD)));
            }
        }
        if r.key == "kitt-ferry"
            && v.span <= 220.
            && (asked || !matches!(f.kittiwake_crossing, sim_core::Availability::Available))
            && let Some(at) = project(p + Vec3::Y * 7.)
        {
            use sim_core::Availability;
            let crossing = match f.kittiwake_crossing {
                Availability::Available => "Crossing open".into(),
                Availability::Queueable { .. } => "Full boats · wait for space".into(),
                Availability::Unavailable(reason) => reason.describe(d),
                Availability::Unknown => "Crossing status unavailable".into(),
            };
            let outlook = f.kittiwake_outlook_kmh.map_or_else(
                || "No current wind outlook".into(),
                |wind| format!("Posted wind outlook · {wind} km/h"),
            );
            label(&painter, at, &crossing, MINT);
            label(&painter, at + egui::vec2(0., 19.), &outlook, theme::BRIGHT);
            if let Some(passenger) = f.poses.iter().position(|pose| pose.ferry_lookout_waiting) {
                let name = &d.people[passenger].name;
                label(
                    &painter,
                    at + egui::vec2(0., 38.),
                    &format!("{name} is waiting to board"),
                    theme::BRIGHT,
                );
            }
        }
        if r.key == "kitt-weather-hut"
            && v.span <= 220.
            && asked
            && let Some(at) = project(p + Vec3::Y * 15.)
        {
            let observer = d.people.iter().find(|person| person.job == j);
            let reading = observer.is_some_and(|person| {
                f.poses
                    .get(person.id)
                    .is_some_and(|pose| pose.room == j && pose.act == Act::Work)
            });
            let ferry = d
                .rooms
                .iter()
                .find(|room| room.key == "kitt-ferry")
                .and_then(|room| room.ferry.as_ref());
            let status = match f.kittiwake_outlook_kmh {
                Some(wind) if ferry.is_some_and(|service| wind > service.max_wind_kmh) => {
                    format!("Ferry wind warning · {wind} km/h")
                }
                Some(wind) => format!("Ferry wind outlook · {wind} km/h"),
                None if reading => format!(
                    "{} is preparing the ferry report",
                    observer.map_or("The observer", |person| person.name.as_str())
                ),
                None => "No current ferry wind report".into(),
            };
            label(&painter, at, &r.name, MINT);
            label(&painter, at + egui::vec2(0., 19.), &status, theme::BRIGHT);
        }
        if let Some(wash) = f.wash_house.filter(|w| w.room == j)
            && v.span <= 220.
            && (asked || wash.water.is_some_and(|w| w.needs_water))
            && let Some(at) = project(p + Vec3::Y * 12.)
        {
            let name = |id: usize| d.people[id].name.as_str();
            let hour = f.minute % 1440 / 60;
            let tubs = sim_core::wash_house::TUBS;
            let status = match (wash.hot, wash.stoking) {
                (_, Some(keeper)) => format!("{} is lighting the copper", name(keeper)),
                (true, None) if wash.tubs_spoken >= tubs => format!(
                    "Copper hot · both tubs booked or in use{}",
                    match wash.waiting {
                        0 => String::new(),
                        n => format!(" · {n} on the bench"),
                    }
                ),
                (true, None) => format!(
                    "Copper hot · {} of {tubs} tubs free until 9 pm",
                    tubs - wash.tubs_spoken
                ),
                (false, None) if wash.lit_by.is_some() => "Copper banked for the night".into(),
                (false, None) if (13..17).contains(&hour) => {
                    "Copper cold · keeper not in yet".into()
                }
                (false, None) if hour < 13 => "Copper cold · lit after 1 pm".into(),
                (false, None) => "Copper cold today".into(),
            };
            let water = wash.water;
            let closed = water.is_some_and(|w| w.needs_water);
            let ink = if wash.hot || closed { GOLD } else { MINT };
            let status = if closed {
                "Tank too low · new soaks postponed".into()
            } else {
                status
            };
            let heading = wash.keeper.map_or_else(
                || format!("Kittiwake wash house · {} °C", wash.temperature),
                |keeper| {
                    format!(
                        "Kittiwake wash house · {} · {} °C",
                        name(keeper),
                        wash.temperature
                    )
                },
            );
            label(&painter, at, &heading, MINT);
            label(&painter, at + egui::vec2(0., 19.), &status, ink);
            if v.span <= 220.
                && asked
                && let Some(load) = f.laundry.first()
            {
                let stage = if f.minute < load.washed_at {
                    "washing a coat"
                } else if f.minute >= load.dry_at {
                    "clean coat ready to collect"
                } else if load.sheltered {
                    "clean coat drying under cover"
                } else {
                    "clean coat out to dry"
                };
                label(
                    &painter,
                    at + egui::vec2(0., 57.),
                    &format!("{} · {stage}", name(load.owner)),
                    MINT,
                );
            }

            if let Some(water) = water.filter(|_| v.span <= 220.) {
                let supply = if water.carrying {
                    format!(
                        "{} has cans from the hall spring",
                        water.keeper.map_or("The keeper", name)
                    )
                } else if water.fetching {
                    format!(
                        "{} is fetching spring water",
                        water.keeper.map_or("The keeper", name)
                    )
                } else if water
                    .delivered_at
                    .is_some_and(|t| f.minute.saturating_sub(t) < 90)
                {
                    format!(
                        "{} topped up the tank",
                        water.keeper.map_or("The keeper", name)
                    )
                } else if closed {
                    "Rain tank awaiting water".into()
                } else {
                    "Rain tank supplying the tubs".into()
                };
                label(&painter, at + egui::vec2(0., 38.), &supply, theme::BRIGHT);
            }
        }
        if let Some(water) = f
            .wash_house
            .and_then(|wash| wash.water)
            .filter(|w| w.source == j)
            && v.span <= 220.
            && asked
            && let Some(at) = project(p + Vec3::Y * 12.)
        {
            let status = if water.reserve_available {
                "Spring reserve · cans ready to fill"
            } else {
                "Spring reserve · today's load drawn"
            };
            label(&painter, at + egui::vec2(0., 44.), status, MINT);
        }
        // What goes in and out of the two trade stations, and why one stopped.
        if v.span <= 220.
            && let Some(bench) = f.workbenches.iter().find(|bench| bench.room == j)
            && let Some(at) = project(p + Vec3::Y * 12.)
        {
            let (title, status) = crate::workbenches::caption(d, bench);
            let stopped = status.contains("stopped");
            if asked || stopped {
                label(&painter, at, &title, MINT);
                let tint = if stopped { GOLD } else { theme::BRIGHT };
                label(&painter, at + egui::vec2(0., 19.), &status, tint);
            }
        }
        if v.span <= 150.
            && let Some(counter) = f.salt_counter.filter(|counter| counter.room == j)
            && (asked || counter.bags == 0)
            && let Some(at) = project(p + Vec3::Y * 3.)
        {
            let ink = if counter.bags == 0 { GOLD } else { MINT };
            label(&painter, at, &salt_status(d, f, counter), ink);
        }
    }
    // Project the hull centreline so the bow and stern are clickable too.
    let mut boat_hit = None;
    for s in feed.fleet.live.values().filter(|s| !s.riders.is_empty()) {
        let bow = s.hull.rotation * Vec3::Z * 5.5;
        let (Some(a), Some(b)) = (project(s.deck() - bow), project(s.deck() + bow)) else {
            continue;
        };
        if let Some(at) = click {
            let t = ((at - a).dot(b - a) / (b - a).length_sq().max(1.)).clamp(0., 1.);
            let label = a.lerp(b, 0.5) + egui::vec2(0., 21.);
            if at.distance(a + (b - a) * t) < (ctx.content_rect().height() * 2.6 / v.span).max(9.)
                || (80. ..3000.).contains(&v.span)
                    && egui::Rect::from_center_size(label, egui::vec2(60., 18.)).contains(at)
            {
                boat_hit = Some(s);
            }
        }
        if v.span > 80. && v.span < 3000. {
            label(
                &painter,
                a.lerp(b, 0.5) + egui::vec2(0., 21.),
                &format!("Ferry · {}", s.riders.len()),
                GOLD,
            );
        }
    }
    let ray = probe.filter(|_| flying || v.span < 180.)
        .and_then(|at| cam.viewport_to_world(transform, Vec2::new(at.x, at.y)).ok());
    let hits = ray.map(|ray| geometry.probe(&feed, ray, flying, flying || v.span < 150.));
    let cabinet = probe.zip(hits.as_ref().and_then(|h| h.cabinet));
    let generator = hits.as_ref().is_some_and(|h| h.generator);
    let choosing = !flight.active() && ctx.input(|i| i.pointer.secondary_clicked());
    let mut people = hits.as_ref().map_or_else(Vec::new, |h| h.people.clone());
    let mut hit = people.first().map(|&(_, i)| i);
    let mut hover_anchor = probe.map(|at| (at, false));
    let mut nearest = if hit.is_some() || cabinet.is_some() || generator { 0. } else { 1. };
    let mut supply = None;
    let upper = v.upper(d);
    for (i, a) in f.poses.iter().enumerate() {
        if !d.people[i].is_active() {
            continue;
        }
        let pos = location(&feed, i);
        let tending_lamp = crate::landmark::tending_lamp(d, a, i);
        if pos.y > 3.9 && !upper && !tending_lamp {
            continue;
        }
        let Some(c) = project(
            pos + Vec3::Y
                * if d.people[i].machine.is_some() {
                    5.
                } else {
                    1.
                },
        ) else {
            continue;
        };
        let selected = match v.peek {
            Some(finder::Target::Resident(id)) => id == i,
            Some(finder::Target::Place(_)) => false,
            None => {
                v.selected == i && v.room.is_none() && v.ferry.is_none() && v.peek_ferry.is_none()
            }
        };
        let subject = selected && (v.follow || v.inspect);
        let visible = d.rooms[a.room].outdoor || a.act == Act::Travel;
        let swim_caption = a.angling.filter(|g| !g.held).map(|g| g.phase.caption());
        let clinic_caption = a.clinic.map(sim_core::ClinicRole::caption);
        let water_caption = f.wash_house.and_then(|wash| {
            let water = wash.water.filter(|w| w.keeper == Some(i))?;
            if water.carrying {
                Some("Carrying spring water")
            } else if water.fetching {
                Some("Fetching spring water")
            } else {
                None
            }
        });
        let lamp_caption = tending_lamp.then_some("Tending the lamp");
        let activity_badge = if let Some(status) = a
            .icon_charge_caption
            .or(swim_caption)
            .or(clinic_caption)
            .or(water_caption)
            .or(lamp_caption)
            && (subject
                || v.span < 120.
                || ((water_caption.is_some()
                    || swim_caption.is_some()
                    || tending_lamp)
                    && v.span <= 220.))
            && painter.clip_rect().contains(c)
        {
            map_labels
                .draw(
                    &painter,
                    c - egui::vec2(0., 17.),
                    &format!("{} · {status}", d.people[i].name),
                    MINT,
                )
                .is_some()
        } else {
            false
        };
        let caption = if painter.clip_rect().contains(c) && (subject || (!flying && supply.is_none())) {
            resident_detail(&feed, v, i, subject)
        } else {
            None
        };
        let marked = activity_badge || caption.is_some();
        if let Some((load, leg)) = caption {
            supply = Some((c, format!("{}\n{load}\n{leg}", d.people[i].name)));
        }
        let local_walk = home_cutaway.as_ref().is_some_and(|(hall, annexes)| {
            let indoors = |room| room == *hall || annexes.contains(&room);
            let yard = d.rooms[*hall].parent;
            a.act == sim_core::Act::Travel
                && d.people[i].machine.is_none()
                && (indoors(a.room)
                    || indoors(a.target)
                    || (!d.can_enter(i, *hall) && (a.room == yard || a.target == yard)))
        });
        if local_walk {
            let leg = d.travel_leg(a.room, a.target, a.crossing);
            let mut from = project(pos + Vec3::Y * 0.35);
            for &point in leg.remaining(progress(f, a)) {
                let next = project(world(point) + Vec3::Y * 0.35);
                if let (Some(from), Some(next)) = (from, next) {
                    painter.line_segment([from, next], (2., MINT));
                }
                from = next;
            }
            label(&painter, c - egui::vec2(0., 18.), &d.people[i].name, MINT);
        }
        if selected && d.people[i].needs_step_free_path && a.act == Act::Travel {
            if let Some(slot) = a.seat
                && let Some(path) = d.seat_path(a.room, slot)
            {
                for pair in path.points().windows(2) {
                    if let (Some(start), Some(end)) =
                        (project(world(pair[0])), project(world(pair[1])))
                    {
                        painter.line_segment([start, end], (1.3, MINT));
                    }
                }
            }
            let mut from = c;
            let mut room = a.room;
            for &j in &a.path {
                let (t, leg) = if room == a.room {
                    (progress(f, a), d.travel_leg(room, j, a.crossing))
                } else {
                    (0., d.leg(room, j))
                };
                for &xyz in leg.remaining(t) {
                    if let Some(next) = project(world(xyz)) {
                        painter.line_segment([from, next], (2., MINT));
                        from = next;
                    }
                }
                room = j;
            }
        }
        // The dish in front of a resident eating at home is clickable: it
        // opens the eater's inspector, where the plate is told first.
        let dish = (v.span < 120.)
            .then(|| crate::goods::home_plate(&feed, i))
            .flatten()
            .and_then(|(_, at)| project(at.translation));
        if let Some(at) = dish
            && !v.quiet_ui
            && ctx
                .pointer_hover_pos()
                .is_some_and(|cursor| cursor.distance(at) < 22.)
            && v.span < 60.
            && let Some(plate) = a.plate
        {
            let story = sim_core::plate::plate_story(d, i, &plate);
            label(&painter, at + egui::vec2(0., 12.), &story.headline, GOLD);
        }
        let visible_in_cutaway = crate::roof_cutaway::same_building(d, cutaway_room, a.room);
        if let Some(at) = probe.filter(|_| {
            subject || (v.span < 180. && (visible || visible_in_cutaway))
        }) {
            let head = project(pos + Vec3::Y * 1.85).unwrap_or(c);
            if hit == Some(i) {
                hover_anchor = Some((head, subject || marked));
            }
            // At distance the silhouette can be only a few pixels wide.
            // Give it a margin, but never steal a direct geometry hit.
            let mut dist = dish.map_or(f32::MAX, |dish| dish.distance(at) / 13.);
            if v.span >= 45. && !flying {
                dist = dist.min(scene_pick::body(at, project(pos).unwrap_or(c), head, 10.));
            }
            if dist < nearest && !crate::freight::riding(&feed, i) && !crate::services::riding(&feed, i)
                && ray.zip(hits.as_ref()).is_none_or(|(ray, hits)| {
                    (pos + Vec3::Y - ray.origin).dot(*ray.direction) < hits.limit
                })
            {
                nearest = dist;
                hit = Some(i);
                hover_anchor = Some((head, subject || marked));
            }
        }
        // In a film-close shot the person is most of the picture: no pin
        // on their chest, and their caption rides above their head.
        let close = v.span < 14. && !flying;
        if subject && !marked && !close {
            painter.circle_stroke(c, 10., (2., GOLD));
        }
        if v.span > 120. && subject {
            painter.circle_filled(
                c,
                3.4,
                if selected || marked {
                    GOLD
                } else if d.people[i].machine.is_some() {
                    BLUE
                } else {
                    MINT
                },
            );
        }
        if !marked && subject {
            if v.span < 80.
                && crate::dining_settle(&feed, a).is_some_and(|settle| settle > 0.)
                && let Some(chair) = project(pos + Vec3::Y * crate::furniture::CHAIR_CUSHION)
            {
                painter.line_segment([c - egui::vec2(0., 8.), chair], (1., GOLD));
            }
            let anchor = if close {
                project(pos + Vec3::Y * (figure_top(&feed.data, i) + 0.2)).unwrap_or(c)
            } else {
                c
            };
            map_labels.resident(&painter, anchor - egui::vec2(0., 17.), &feed, i);
        }
    }
    if let Some((at, text)) = supply {
        draw_supply_caption(&painter, at, text);
    }
    if choosing && let Some(at) = probe {
        if people.is_empty() && let Some(i) = hit {
            people.push((nearest, i));
        }
        if !people.is_empty() || pointed_room.is_some() || cabinet.is_some() || generator {
            *choices = Some(crate::scene_pick::Choices {
                at, people, room: pointed_room, cabinet: cabinet.map(|(_, j)| j), generator,
            });
            return Ok(());
        }
    }
    if let Some((resident, _)) = cue_hit {
        v.quiet_ui = false;
        navigation::go(
            v,
            &feed,
            &mut watch,
            navigation::Destination::Inspect(finder::Target::Resident(resident)),
            navigation::Source::Scene,
        );
        return Ok(());
    }
    if let (Some(i), Some((head, labelled))) = (hit, hover_anchor) {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        if !labelled {
            map_labels.resident(&painter, head - egui::vec2(0., 17.), &feed, i);
        }
    } else if let Some((at, room)) = cabinet {
        if click.is_some() {
            navigation::change_camera(v, |v| v.fridge = Some(room));
            return Ok(());
        }
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        let name = if d.rooms[room].key == sim_core::power::CAFE {
            "cold store"
        } else {
            "fridge"
        };
        label(&painter, at - egui::vec2(0., 22.), &format!("Inspect {name}"), MINT);
    } else if generator && let Some(at) = probe {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        label(&painter, at - egui::vec2(0., 22.), "Inspect generator", MINT);
    } else if let Some(room) = pointed_room
        && !d.rooms[room].outdoor
        && v.span < 180.
        && !crate::roof_cutaway::same_building(d, cutaway_room, room)
        && let Some(at) = probe
    {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        let name = &d.rooms[room].name;
        let text = if sim_preview::storefront::trade(d, room).is_some() {
            format!("{name} · {}", crate::storefront::status(d, f, room))
        } else {
            format!("Look inside · {name}")
        };
        let galley = painter.layout(text, FontId::proportional(13.), MINT, 260.);
        let rect = egui::Rect::from_center_size(
            at - egui::vec2(0., 16. + galley.size().y / 2.), galley.size(),
        );
        let bounds = painter.clip_rect().shrink(5.).shrink2(rect.size() / 2.);
        let rect = if bounds.is_positive() {
            egui::Rect::from_center_size(bounds.clamp(rect.center()), rect.size())
        } else {
            rect
        };
        painter.rect_filled(rect.expand(5.), 6., theme::scrim(230));
        painter.galley(rect.min, galley, MINT);
    }
    // A hover probe must never initiate navigation.
    let hit = hit.filter(|_| click.is_some());
    let generator_hit = (generator && hit.is_none() && click.is_some())
        .then(|| crate::spirit::Subject::Generator.inspector(&feed));
    let target = if let Some(generator) = generator_hit {
        Some(navigation::Destination::Inspect(generator))
    } else if let Some(room) = outage_hit {
        Some(navigation::Destination::Inspect(finder::Target::Place(
            room,
        )))
    } else if let Some(town) = town_hit {
        Some(navigation::Destination::Inspect(finder::Target::Place(
            d.center(town),
        )))
    } else if let Some(room) = landmark_hit {
        Some(navigation::Destination::Inspect(finder::Target::Place(
            room,
        )))
    } else if let Some(s) = boat_hit
        && (hit.is_none() || v.span > 80.)
    {
        Some(navigation::Destination::InspectFerry(s.id))
    } else if let Some(i) = hit {
        Some(navigation::Destination::Inspect(finder::Target::Resident(
            i,
        )))
    } else {
        room_hit.map(|id| navigation::Destination::Inspect(finder::Target::Place(id)))
    };
    if let Some(target) = target {
        navigation::go(v, &feed, &mut watch, target, navigation::Source::Scene);
    }
    Ok(())
}

pub(crate) fn follow_ferry(v: &mut View, feed: &Feed, s: &ferry::Sailing) {
    crate::navigation::change_camera(v, |v| show_ferry(v, feed, s));
}

fn show_ferry(v: &mut View, feed: &Feed, s: &ferry::Sailing) {
    let selected = v
        .peek
        .and_then(finder::Target::resident)
        .unwrap_or(v.selected);
    let rider = if s.riders.contains(&selected) {
        selected
    } else {
        s.riders[0]
    };
    select_resident(v, feed, rider);
    v.ferry = Some(s.id);
    v.atlas = false;
    v.follow = true;
    v.zoom = 24.;
    v.span = v.zoom;
    v.tilt = 0.65;
    v.yaw = 0.76;
    v.aim = s.deck() + Vec3::Y;
    v.focus = v.aim;
}

fn ferry_service(ui: &mut egui::Ui, feed: &Feed, room: usize) {
    use sim_core::ferry_parts::Phase;
    let launch = &feed.view.ferry_launch;
    if launch.serial.is_none() || room != launch.berth {
        return;
    }
    let d = &feed.data;
    let Some(kind) = d
        .thing_kinds
        .iter()
        .find(|kind| kind.key == sim_core::ferry_parts::KIND)
    else {
        return;
    };
    if let Some(k) = launch.fault {
        ui.colored_label(GOLD, "Ferry tied up for repair");
        let part = &kind.faults[k];
        match launch.phase {
            Phase::Idle => {
                ui.label("Waiting for the ferry crew to check the fault.");
            }
            Phase::Diagnosing(crew) => {
                ui.label(format!("{} is checking the launch.", d.people[crew].name));
            }
            Phase::WaitingForPart => {
                ui.label(format!("Failed part · {}", part.name));
                let item = d.item_id(&format!("ferry-spare-{}", part.key));
                if let Some(spare) = feed
                    .view
                    .storied_objects
                    .iter()
                    .find(|thing| thing.item == item)
                {
                    let location = match spare.place {
                        sim_core::Place::Stored(locker) => d.containers[locker].name.as_str(),
                        sim_core::Place::Carried(who) | sim_core::Place::Worn(who) => {
                            d.people[who].name.as_str()
                        }
                        sim_core::Place::Room(room) => d.rooms[room].name.as_str(),
                    };
                    ui.label(format!("Replacement · {location}"));
                } else {
                    ui.label("Waiting for a replacement at the Ferry spare-parts locker.");
                }
            }
            Phase::Installing { crew, due, .. } => {
                ui.label(format!(
                    "{} is fitting the replacement {} · due at {}",
                    d.people[crew].name,
                    part.name.to_lowercase(),
                    time_of_day(due)
                ));
            }
        }
    }
    if let Some((crew, k, minute)) = launch.last_install {
        ui.label(format!(
            "{} installed the {} on {} at {}.",
            d.people[crew].name,
            kind.faults[k].name.to_lowercase(),
            calendar(minute),
            time_of_day(minute)
        ));
    }
}

fn inspect_ferry(ui: &mut egui::Ui, v: &mut View, feed: &Feed, s: &ferry::Sailing) {
    let id = s.id;
    let d = &feed.data;
    let town = |r| &d.settlements[d.district(r)].name;
    ui.heading("Passenger ferry");
    ferry_service(ui, feed, id.service);
    ui.strong(format!("{} → {}", town(id.from), town(id.to)));
    ui.label(format!(
        "{} {} → {} {}",
        d.rooms[id.from].name,
        time_of_day(id.start),
        d.rooms[id.to].name,
        time_of_day(id.end)
    ));
    let phase = s.phase();
    ui.add(
        egui::ProgressBar::new(s.progress)
            .text(format!("{phase} · {} min left", id.end - feed.view.minute)),
    );
    if v.follow && v.ferry == Some(id) {
        if ui.key("Stop following ferry").clicked() {
            v.release_follow();
            v.peek_ferry = Some(id);
        }
    } else if ui.key("Follow ferry").clicked() {
        follow_ferry(v, feed, s);
    }
    ui.separator();
    ui.strong(format!("Passengers ({})", s.riders.len()));
    for &i in &s.riders {
        if ui
            .link(&d.people[i].name)
            .on_hover_text("Follow this passenger ashore")
            .clicked()
        {
            navigation::change_camera(v, |v| select_resident(v, feed, i));
            v.follow = true;
        }
        let pose = &feed.view.poses[i];
        if let Some(resource) = pose.load {
            ui.weak(format!("Load: {}", d.resources[resource].name));
        }
        if let Some(peer) = pose.visit_peer {
            ui.weak(format!(
                "Meeting {} at {}",
                d.people[peer].name, d.rooms[pose.dest].name
            ));
        }
    }
}

pub(crate) fn finder_activity(act: Act) -> &'static str {
    match act {
        Act::Work | Act::Assist => "Working",
        Act::Travel => "Traveling",
        Act::Eat => "Eating",
        Act::Talk => "Talking",
        Act::Sleep => "Sleeping",
        Act::Personal => "Leisure",
        _ => "Between activities",
    }
}

fn object_history_link(
    ui: &mut egui::Ui,
    v: &mut View,
    feed: &Feed,
    watch: &mut observer::Watch,
    serial: u32,
    label: impl Into<egui::WidgetText>,
) {
    if ui
        .link(label)
        .on_hover_text(format!(
            "Open the history of this individual object (#{serial})"
        ))
        .clicked()
    {
        crate::navigation::go(
            v,
            feed,
            watch,
            crate::navigation::Destination::Chronicle(crate::chronicle::Page::Object(serial)),
            crate::navigation::Source::Scene,
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum ResidentPage {
    Now,
    Life,
}

fn inspect(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    let d = &feed.data;
    let inspected_sailing = v
        .peek_ferry
        .or_else(|| v.peek.is_none().then_some(v.ferry).flatten());
    let ferry = inspected_sailing.map(|id| (id.service, id.from, id.to, id.start));
    let subject = (
        v.peek
            .or_else(|| v.room.map(finder::Target::Place))
            .unwrap_or(finder::Target::Resident(v.selected)),
        ferry.filter(|_| v.peek.is_none()),
    );
    let mut page = ResidentPage::Now;
    if let (finder::Target::Resident(i), None) = subject {
        let key = ui.id().with("resident page");
        page = ui.data(|data| data.get_temp::<(usize, ResidentPage)>(key))
            .filter(|(id, _)| *id == i).map_or(ResidentPage::Now, |(_, p)| p);
        ui.heading(&d.people[i].name);
        if d.people[i].is_active() {
            ui.horizontal_wrapped(|ui| {
                if v.follow && v.ferry.is_none() && v.selected == i {
                    if icons::selectable(ui, true, Icon::Follow, "Stop following").clicked() {
                        v.release_follow();
                    }
                } else if icons::button(ui, Icon::Follow, "Follow").clicked() {
                    finder::apply(v, feed, watch, subject.0, finder::Action::Follow);
                }
                observer::watchlist::pin_button(ui, watch, subject.0);
                if let Some((s, _)) = feed.fleet.passenger(i) && ui.key("Inspect ferry").clicked() {
                    follow_ferry(v, feed, s);
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (to, icon, title) in [(ResidentPage::Now, Icon::Clock, "Now"), (ResidentPage::Life, Icon::Spiral, "Life")] {
                    if icons::selectable(ui, page == to, icon, title).clicked() {
                        page = to;
                    }
                }
            });
            ui.data_mut(|data| data.insert_temp(key, (i, page)));
        } else {
            page = ResidentPage::Life;
        }
        ui.separator();
    }
    egui::ScrollArea::vertical().id_salt((subject, page)).show(ui, |ui| {
        if let Some(s) = inspected_sailing.and_then(|id| feed.fleet.live.get(&id)) {
            inspect_ferry(ui, v, feed, s);
            return;
        }
        let i = match subject.0 {
            finder::Target::Place(room) => return place::show(ui, v, feed, watch, room),
            finder::Target::Resident(i) => i,
        };
        resident(ui, v, feed, watch, i, page);
    });
}

fn resident(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch, i: usize, page: ResidentPage) {
    let (d, f) = (&feed.data, &feed.view);
    let p = &d.people[i];
    if page == ResidentPage::Now {
        ui.colored_label(MINT, format!("{} {}", p.name, observer::news::doing(d, f, i)));
        if f.focus.0 != i {
            ui.spinner();
            return;
        }
        let a = &f.focus.1;
        if let Some(reason) = why::decision_reason(d, i, a) {
            ui.label(reason);
        }
        let clock = if let Some((game, _)) = crate::field_game::player(f, i) {
            let (title, detail) = crate::field_game::caption(feed, game);
            ui.label(format!("{title} · {detail}"));
            game.match_clock()
        } else if let Some((ring, _)) = crate::ring::at_rope(f, i) {
            let (title, detail) = crate::ring::caption(feed, ring);
            ui.label(format!("{title} · {detail}"));
            None
        } else {
            Some(a.start..a.end)
        };
        if let Some(span) = clock.filter(|span| span.contains(&f.minute)) {
            let remaining = span.end - f.minute;
            let elapsed = f.visual_time() - span.start as f64;
            ui.add(egui::ProgressBar::new((elapsed / (span.end - span.start) as f64) as f32)
                .text(format!("{remaining} min left")));
        }
        join::resident(ui, v, feed, watch, i);
        ui.separator();
        talk::last_talk(ui, v, feed, i);
        whisper_section(ui, v, feed, i);
        if f.poses[i].angling.is_none() && (f.fishing.bar.is_none() || f.fishing.urged) {
            crate::rod::section(ui, feed, i, v, watch);
        }
        return;
    }
    for meal in f.rover_meals.iter().filter(|r| r.who == i) {
        let dish = sim_core::kitchen::dish_name(d, meal.dish);
        let cook = &d.people[meal.cook].name;
        let last = crate::chronicle::clock(meal.last_minute);
        let count = if meal.meals == 1 { "a plate".into() } else { format!("{} plates", meal.meals) };
        ui.colored_label(GOLD, format!("You brought {} {count} · Last was {cook}’s {dish} on {last}", p.name));
    }
    for favor in f.rover_favors.iter().filter(|r| r.who == i) {
        let place = &d.rooms[favor.station].name;
        let last = crate::chronicle::clock(favor.last_minute);
        let count = if favor.runs == 1 { "once".into() } else { format!("{} times", favor.runs) };
        ui.colored_label(GOLD, format!("You brought salt to {place} for {} {count} · Last on {last}", p.name));
    }
    let resident = crate::spirit::Subject::Resident(i);
    crate::spirit::entry(ui, v, feed, watch, resident);
    if v.embodiment.as_ref().is_some_and(|active| active.subject == resident)
        && let Some(room) = resident.room(feed)
        && ui.link(&d.rooms[room].name).clicked()
    {
        crate::spirit::related(v, feed, watch, finder::Target::Place(room));
    }
    if p.is_active() {
        ui.colored_label(MINT, format!("{} {}", p.name, observer::news::doing(d, f, i)));
        if f.focus.0 == i {
            portrait(ui, v, feed, watch, i);
            // The angler's own card lets you take the rod without skipping to a bite.
            if f.poses[i].angling.is_some() {
                crate::rod::section(ui, feed, i, v, watch);
            } else if f.pursuits.iter().any(|(p, people)| p.playable() && people.contains(&i)) {
                join::resident(ui, v, feed, watch, i);
            } else {
                crate::rod::section(ui, feed, i, v, watch);
                crate::throwing::section(ui, feed, i);
                crate::cooking::section(ui, feed, i);
                crate::dice::section(ui, feed, i);
            }
            plans_section(ui, v, feed);
            food_section(ui, v, feed);
        }
    }
    resident_family(ui, v, watch, feed, i);
    if !p.is_active() {
        ui.label("Inactive resident");
        return;
    }
    plate_section(ui, feed, i);
    kitchen_circle(ui, v, feed, watch, i);
    if f.focus.0 == i {
        life_folds(ui, v, feed, watch, i);
    }
}

/// The rest of a resident's life, closed until asked for: who they know, what
/// they remember, how they feel and what they own.
fn life_folds(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch, i: usize) {
    let (d, f) = (&feed.data, &feed.view);
    let a = &f.focus.1;
    if !f.feuds.is_empty() {
        let names: Vec<_> = f.feuds.iter().filter_map(|&k| d.people.get(k)).map(|q| q.name.as_str()).collect();
        ui.colored_label(GOLD, format!("Feuding with {}", names.join(", ")));
    }
    if !a.bonds.is_empty() {
        ui.collapsing("Relationships", |ui| {
            for (&j, b) in &a.bonds {
                ui.horizontal_wrapped(|ui| {
                    if ui.link(&d.people[j].name).clicked() {
                        select(v, feed, j);
                    }
                    if let Some(romance) = b.romance {
                        ui.label(if romance.mutual { "Mutual romantic interest" } else { "Chose to stay friends" });
                    }
                    if ui.link("Shared history").clicked() {
                        let (first, second) = crate::chronicle::social::pair(i, j);
                        watch.chronicle.open_page(crate::chronicle::Page::Pair(first, second));
                    }
                });
            }
        });
    }
    if !a.memories.is_empty() {
        ui.collapsing("Memories", |ui| {
            for (_, note) in a.memories.iter().rev() {
                ui.label(note);
            }
        });
    }
    ui.collapsing("Needs", |ui| {
        for (name, value) in f.needs {
            ui.add(egui::ProgressBar::new(value as f32 / 100.).text(format!("{name} {value}")));
        }
    });
    let mut things = f
        .storied_objects
        .iter()
        .filter(|thing| {
            thing.place.holder(d) == Some(i)
                || (thing.owner == sim_core::Owner::Person(i)
                    && (thing.item.is_some_and(|item| d.items[item].category == "outerwear")
                        || f.chronicle.accounts.objects.contains_key(&thing.serial)))
        })
        .peekable();
    if things.peek().is_some() {
        ui.collapsing("Belongings", |ui| {
            for thing in things {
                let location = match thing.place {
                    sim_core::Place::Worn(_) => "wearing it",
                    sim_core::Place::Room(room) => d.rooms[room].name.as_str(),
                    sim_core::Place::Stored(container) => d.containers[container].name.as_str(),
                    _ => "on their person",
                };
                object_history_link(ui, v, feed, watch, thing.serial, format!("{} · {location}", thing.name));
            }
        });
    }
}

fn event_time(minute: u64, now: u64) -> String {
    let elapsed = now.saturating_sub(minute);
    let age = match elapsed {
        0 => "now".to_string(),
        1..=59 => format!("{elapsed}m ago"),
        60..=1439 => format!("{}h {}m ago", elapsed / 60, elapsed % 60),
        _ => format!("{}d {}h ago", elapsed / 1440, elapsed / 60 % 24),
    };
    format!(
        "Day {} {:02}:{:02} · {age}",
        minute / 1440 + 1,
        minute / 60 % 24,
        minute % 60,
    )
}

/// An open ferry's status in words: plain "open", or in fog what a crossing
/// starting now loses and whether Storm Cape Light's lamp is halving it.
fn ferry_fog_status(d: &sim_core::Content, f: &bridge::Frame, ferry: usize) -> String {
    let Some(&(_, applied, unlit)) = f.ferry_fog.iter().find(|row| row.0 == ferry) else {
        return "open".to_owned();
    };
    if unlit == 0 {
        return "open".to_owned();
    }
    let light = f.light_station.map_or("the lighthouse", |r| {
        d.settlements[d.district(r)].name.as_str()
    });
    if applied < unlit {
        format!("open in fog: +{applied} min a crossing, not +{unlit}, {light} is lit")
    } else {
        format!("open in fog: +{unlit} min a crossing, {light} is dark (no lamp on its shelf)")
    }
}

#[cfg(test)]
mod map_frame_tests {
    use super::*;

    #[test]
    fn the_map_frames_the_island_clear_of_its_dock() {
        // An island 30 km wide and 8 km deep: the width decides the span.
        let (min, max) = (Vec3::new(0., 0., -4000.), Vec3::new(30000., 0., 4000.));
        let (aim, span) = overview_frame(min, max);
        let width = span * 1.5;
        let (left, right) = (aim.x - width / 2., aim.x + width / 2.);
        // The dock covers the right quarter of the window.
        let free = right - width * 0.25;
        assert!(left < min.x && max.x < free, "{left} {free}");
        assert!(span >= 8000. * 1.3);
        // The island sits in the middle of what is left.
        assert!(((left + free) / 2. - 15000.).abs() < 1.);
    }
}

/// Follow the island through a cold snap and a save, right up to the
/// minute someone serves a meal for the neighbour who took them in.
#[test]
#[ignore = "plays up to ten days with the whole island"]
fn live_words_at_a_supper_after_the_storm() {
    let mut sim = sim_core::Sim::new(42, sim_core::EVERYONE);
    sim.advance(3 * 1440);
    let (state, agents) = sim.snapshot();
    let mut sim = sim_core::Sim::restore(state, agents).unwrap();
    for minute in 3 * 1440 + 1..=10 * 1440 {
        sim.advance(minute);
        let Some(host) = sim.welcomes().iter().find_map(|w| {
            (w.shelter.is_some() && w.supper().is_some()).then_some(w.host)
        }) else { continue };
        sim.check();
        let feed = Feed::from_sim(42, sim, minute);
        let (e, start, end) = live_words(&feed.view, host).expect("the table can be heard");
        assert_eq!(e.kind, "supper");
        assert_eq!(e.said.len(), 3);
        assert_eq!(start, minute);
        assert!(end > start);
        return;
    }
    panic!("nobody got to the table");
}
