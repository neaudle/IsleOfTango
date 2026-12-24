mod cold_store;
pub(crate) mod join;
mod ecosystem;
mod map_labels;
pub(crate) mod observations;
mod reading;
mod run_until;
mod toolbar;
mod whispered;

use super::*;
use egui::{Color32 as C, FontId, Pos2, RichText, pos2};
const GOLD: C = C::from_rgb(255, 208, 114);
const MINT: C = C::from_rgb(128, 230, 207);
const BLUE: C = C::from_rgb(120, 200, 255);
fn label(p: &egui::Painter, at: Pos2, text: &str, c: C) {
    let font = FontId::proportional(12.);
    let g = p.layout_no_wrap(text.into(), font, c);
    let rect = egui::Rect::from_center_size(at, g.size());
    p.rect_filled(
        rect.expand2(egui::vec2(4., 2.)),
        3.,
        C::from_black_alpha(175),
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

/// The caption over a forager on their off-season trade: where the winter
/// shift is, what it mends, and why they are not at their own work.
fn trade_caption(d: &sim_core::Content, f: &bridge::Frame, i: usize) -> Option<(String, String)> {
    let frame = f
        .second_trades
        .iter()
        .find(|frame| frame.trade.worker == i && frame.trade.ended.is_none())?;
    let t = &frame.trade;
    let a = &f.poses[i];
    let (host, home) = (&d.rooms[t.host].name, &d.rooms[t.home].name);
    let load = match &frame.gear {
        Some((tool, left, uses)) => {
            format!("Winter trade at the {host}\nThe {tool} is worn to {left} of {uses} uses")
        }
        None => format!(
            "Winter trade at the {host}\nTools mended this winter: {}",
            t.mended.len()
        ),
    };
    let leg = if a.act == Act::Work && a.room == t.host {
        format!("Mending gear at the {host}")
    } else if a.act == Act::Travel && a.dest == t.host {
        format!("Walking to the {host} · the {home} is bare")
    } else {
        format!("Off season · the {home} is bare until spring")
    };
    Some((load, leg))
}

fn winter_trade_history(d: &sim_core::Content, f: &bridge::Frame, i: usize) -> Option<String> {
    let frame = f
        .second_trades
        .iter()
        .find(|frame| frame.trade.worker == i && !frame.mended_tools.is_empty())?;
    let host = &d.rooms[frame.trade.host].name;
    Some(format!(
        "Winter trade at the {host}\nTools mended: {}",
        frame.mended_tools.join(", ")
    ))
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

fn harbor_help_caption(
    d: &sim_core::Content,
    f: &bridge::Frame,
    i: usize,
) -> Option<(String, String)> {
    let pose = &f.poses[i];
    if pose.act != Act::Eat {
        return None;
    }
    let handoff = f.events.iter().find(|e| {
        e.system == "harbor-help"
            && e.kind == "handoff"
            && e.peer == Some(i)
            && e.room == pose.room
            && e.time == pose.start
    })?;
    let sim_core::Payload::HarborHelp { item, .. } = handoff.payload else {
        return None;
    };
    let ask = f.events.iter().find(|e| {
        handoff.parents.contains(&e.id) && e.system == "harbor-help" && e.kind == "asked"
    })?;
    let lead = f
        .events
        .iter()
        .find(|e| ask.parents.contains(&e.id) && e.system == "harbor-help" && e.kind == "refused")
        .map_or_else(
            || "The ferry was suspended by wind.".into(),
            |e| e.detail.clone(),
        );
    Some((
        lead,
        format!(
            "{} brought a {} after {} asked.",
            d.people[handoff.actor].name, d.items[item].name, d.people[ask.actor].name
        ),
    ))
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

/// How long a closed inquiry's caption stays over the people in it.
const INQUIRY_AFTERGLOW: u64 = 240;

/// The caption over the investigator of missing things, and over an owner
/// they told: what is being looked into, what kind of evidence there is so
/// far, and where the investigator is going next. Only people who have
/// spoken are named; the witnesses still to be asked are not.
fn inquiry_caption(d: &sim_core::Content, f: &bridge::Frame, i: usize) -> Option<(String, String)> {
    use sim_core::inquiry::CaseEnd;
    // A resident a hearing ordered away, for as long as they are still here.
    if let Some(e) = f
        .exiles
        .iter()
        .find(|e| e.person == i && e.left_at.is_none())
    {
        let load = format!(
            "Ordered to leave on the next mainland boat\nHearing on day {}",
            e.ruled_at / 1440 + 1
        );
        let mut leg = if e.set_out_for.is_some() {
            "Going to the harbour for the boat".to_string()
        } else {
            "Waiting for a boat to come".to_string()
        };
        if e.missed > 0 {
            leg += &format!(" · {} boat(s) did not come", e.missed);
        }
        return Some((load, leg));
    }
    let case = f.inquiry.as_ref()?;
    let who = |j: usize| d.people[j].name.as_str();
    let fresh = case.closed_at == 0 || f.minute < case.closed_at + INQUIRY_AFTERGLOW;
    if !fresh {
        return None;
    }
    if case.investigator == i {
        let things = case
            .reports
            .iter()
            .map(|r| format!("{}'s {}", who(r.owner), r.what))
            .collect::<Vec<_>>()
            .join(" and ");
        let witnesses: usize = case.reports.iter().map(|r| r.statements.len()).sum();
        let seen = case.reports.iter().filter(|r| r.seen.is_some()).count();
        let load = format!(
            "Looking into {things}\n{} claims · {witnesses} witness · {seen} seen",
            case.reports.len()
        );
        let held: usize = case.reports.iter().filter(|r| r.in_hands.is_some()).count();
        let load = if held > 0 {
            format!("{load} · {held} in someone's hands")
        } else {
            load
        };
        let leg = match case.end {
            Some(CaseEnd::RuledOut) => "Ruled out: each was left behind".to_string(),
            Some(CaseEnd::LeftOpen) => "Left open: nobody blamed".to_string(),
            Some(CaseEnd::Heard(ruling)) => format!("Hearing held · {}", ruling.label()),
            None if case.awaiting_hearing().is_some() => {
                let (_, k) = case.awaiting_hearing().unwrap();
                format!("Proven · to put it to {}", who(k))
            }
            None => match case.sites_left().next() {
                Some(site) if f.poses[i].room == site => {
                    format!("Looking round the {}", d.rooms[site].name)
                }
                Some(site) => format!("Next: the {}", d.rooms[site].name),
                None => "Asking who sat at those tables".to_string(),
            },
        };
        return Some((load, leg));
    }
    // The resident a hearing ruled on, while the ruling is fresh.
    if let Some(CaseEnd::Heard(ruling)) = case.end
        && let Some(r) = case
            .reports
            .iter()
            .find(|r| r.ruled.is_some() && r.in_hands.is_some_and(|(k, _)| k == i))
    {
        return Some((
            format!("Heard over {}'s {}", who(r.owner), r.what),
            ruling.label().to_string(),
        ));
    }
    // An accusation is shown as what it is: the owner's word.
    if case.end.is_none()
        && let Some(r) = case
            .reports
            .iter()
            .find(|r| r.accused.is_some_and(|(k, _)| k == i) && r.proven().is_none())
    {
        return Some((
            format!("{} says they have the {}", who(r.owner), r.what),
            "A claim · not proven".to_string(),
        ));
    }
    let r = case.reports.iter().find(|r| r.owner == i && r.told)?;
    if r.ruled.is_some() {
        let k = r.in_hands.map_or(case.investigator, |(k, _)| k);
        return Some((
            format!("Told a hearing found {} kept their {}", who(k), r.what),
            format!("{} saw it with them · hearing held", who(case.investigator)),
        ));
    }
    let by = r.statements.first().map_or_else(
        || who(case.investigator).to_string(),
        |&(w, _)| who(w).to_string(),
    );
    Some((
        format!("Told their {} was left behind", r.what),
        format!("{by} saw it · not taken"),
    ))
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
    p.rect_filled(rect, 5., C::from_rgb(18, 35, 43));
    p.galley(rect.min + padding, galley, MINT);
}

/// The dish a resident is eating at home: the telling line first (who made
/// it and how it came off the stove), then taste, making and any choice made
/// for a particular person one click further. An untraced portion says so.
fn plate_section(ui: &mut egui::Ui, v: &mut View, feed: &Feed, i: usize) {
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
            if let Some(id) = story.cooked
                && ui.link("See the cooking in the Log").clicked()
            {
                v.history = true;
                v.event_back.clear();
                v.event = Some(id);
            }
        });
    }
    ui.separator();
}

/// The small circle around a resident who asks neighbours round: the last
/// few suppers they shared and whether the guest came back to her door, and
/// from the guest's side, who fed them. Every line is the island's own record
/// of that supper or visit; nobody with no supper on record gets a section.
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
            .on_hover_text("Open this in the Log")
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

/// A resident's own history with the sailcloth neckerchief: what is true
/// now, the wearer they first saw it on, why they passed on it or folded it
/// away, who took it up after seeing it on them, and where on the island it
/// is still worn. Every line is the island's record; someone who never met a
/// wearer and never wore one gets no section.
fn trend_section(
    ui: &mut egui::Ui,
    v: &mut View,
    feed: &Feed,
    watch: &mut observer::Watch,
    i: usize,
) {
    use sim_core::trends::{NECKERCHIEF_TREND, Take, Uptake};
    let (d, f) = (&feed.data, &feed.view);
    let ours = |t: &&Take| t.trend == NECKERCHIEF_TREND;
    let mine = f.trends.iter().rev().filter(ours).find(|t| t.who == i);
    let picked_up: Vec<&Take> = f
        .trends
        .iter()
        .filter(ours)
        .filter(|t| t.from == Some(i) && t.cut().is_some())
        .collect();
    if mine.is_none() && picked_up.is_empty() {
        return;
    }
    ui.separator();
    ui.colored_label(GOLD, "Sailcloth neckerchief");
    let mut open = |ui: &mut egui::Ui, id: u64| {
        if ui
            .small_button("Log")
            .on_hover_text("Open this in the Log")
            .clicked()
        {
            watch.chronicle.open_page(crate::chronicle::Page::Event(id));
        }
    };
    if let Some(t) = mine {
        let (status, event) = match t.stage {
            Uptake::Wearing { event, .. } => ("Wearing one now", Some(event)),
            Uptake::Wants => ("Wants one; has not cut it yet", None),
            Uptake::Noticed => ("Has seen it; not made up their mind", None),
            Uptake::Passed { event } => ("Passed on it", Some(event)),
            Uptake::LetGo => ("Interest faded", None),
            Uptake::Folded { event, .. } => ("Wore one; folded it away", Some(event)),
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(status);
            match t.from {
                Some(w) => {
                    ui.weak("· first seen on");
                    if ui.link(&d.people[w].name).clicked() {
                        select(v, feed, w);
                    }
                }
                None => {
                    ui.weak("· cut the first one");
                }
            }
            if let Some(id) = event.or(Some(t.seen))
                && f.events.iter().any(|e| e.id == id)
            {
                open(ui, id);
            }
        });
        if !t.note.is_empty() {
            ui.weak(&t.note);
        }
        if !t.end_note.is_empty() {
            ui.weak(&t.end_note);
        }
    }
    if !picked_up.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.weak("Took it up after seeing it on them:");
            for t in picked_up.iter().take(6) {
                if ui.link(&d.people[t.who].name).clicked() {
                    select(v, feed, t.who);
                }
                ui.weak(if t.wearing() { "(wearing)" } else { "(folded)" });
            }
        });
    }
    // Still in fashion? Count each wearer's latest record by home settlement.
    let mut latest = std::collections::BTreeMap::new();
    for t in f.trends.iter().filter(ours) {
        latest.insert(t.who, t);
    }
    let mut towns: std::collections::BTreeMap<&str, usize> = Default::default();
    for t in latest.values().filter(|t| t.wearing()) {
        let town = &d.settlements[d.district(d.people[t.who].home)].name;
        *towns.entry(town.as_str()).or_default() += 1;
    }
    ui.weak(if towns.is_empty() {
        "Nobody on the island wears one now.".to_string()
    } else {
        let list: Vec<String> = towns.iter().map(|(t, n)| format!("{n} in {t}")).collect();
        format!("Worn now by {}.", list.join(", "))
    });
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
                    "family/birth" | "family/ready for floor play"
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
fn social_partner(frame: &bridge::Frame, resident: usize) -> Option<(&'static str, usize)> {
    let pose = frame.poses.get(resident)?;
    let label = match pose.act {
        Act::Talk => "Talking with",
        Act::Assist => "Sharing a favor with",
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
fn live_words(frame: &bridge::Frame, i: usize) -> Option<(&sim_core::Event, u64, u64)> {
    let pose = frame.poses.get(i)?;
    if let Some((_, j)) = social_partner(frame, i) {
        let event = frame.events.iter().find(|e| {
            e.time == pose.start
                && e.room == pose.room
                && !e.said.is_empty()
                && matches!(e.kind.as_str(), "accepted" | "mutual interest" | "declined" | "first evening" | "evening together" | "met")
                && ((e.actor == i && e.peer == Some(j)) || (e.actor == j && e.peer == Some(i)))
        })?;
        return Some((event, pose.start, pose.end.min(frame.poses[j].end)));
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
                || (e.system == "meetup" && e.kind == "stood up"))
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
const LINE_SECONDS: f64 = 4.5;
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

/// A line of speech over a resident's head. Returns nothing, and draws
/// nothing, when it would leave the view or cover another bubble.
fn speech_bubble(
    painter: &egui::Painter,
    head: Pos2,
    text: &str,
    opacity: f32,
    placed: &mut Vec<egui::Rect>,
) -> Option<egui::Rect> {
    let ink = C::from_rgb(30, 38, 42).gamma_multiply(opacity);
    let paper = C::from_rgb(247, 241, 226).gamma_multiply(opacity);
    let galley = painter.layout(text.to_owned(), FontId::proportional(13.5), ink, 220.);
    let size = galley.size() + egui::vec2(18., 12.);
    let rect = egui::Rect::from_center_size(head - egui::vec2(0., 12. + size.y / 2.), size);
    if !painter.clip_rect().contains_rect(rect)
        || placed.iter().any(|other| other.expand(3.).intersects(rect))
    {
        return None;
    }
    painter.rect_filled(rect, 8., paper);
    painter.add(egui::Shape::convex_polygon(
        vec![
            pos2(head.x - 6., rect.bottom() - 1.),
            pos2(head.x + 6., rect.bottom() - 1.),
            pos2(head.x, rect.bottom() + 8.),
        ],
        paper,
        egui::Stroke::NONE,
    ));
    painter.galley(rect.min + egui::vec2(9., 6.), galley, ink);
    placed.push(rect);
    Some(rect)
}

/// Draw what the pair around `event` is saying. True once a bubble is up.
#[allow(clippy::too_many_arguments)]
fn speak(
    ctx: &egui::Context,
    painter: &egui::Painter,
    frame: &bridge::Frame,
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
    let Some(head) = positions.get(line.who).copied().flatten() else {
        return (false, false);
    };
    let Some(rect) = speech_bubble(painter, head, &line.text, 1., placed) else {
        return (false, false);
    };
    let mut hit = click.is_some_and(|p| rect.contains(p));
    // The line it answers stays up, faded, over the one who said it.
    if at > 0
        && let previous = &event.said[at - 1]
        && previous.who != line.who
        && let Some(head) = positions.get(previous.who).copied().flatten()
        && let Some(rect) = speech_bubble(painter, head, &previous.text, 0.5, placed)
    {
        hit |= click.is_some_and(|p| rect.contains(p));
    }
    (true, hit)
}

fn conversation_cues(
    ctx: &egui::Context,
    painter: &egui::Painter,
    view: &View,
    feed: &Feed,
    figures: &Query<(&crate::scene::Figure, &GlobalTransform, &Visibility)>,
    project: impl Fn(Vec3) -> Option<Pos2>,
    click: Option<Pos2>,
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
    let priority = if view.follow {
        Some(view.selected)
    } else if view.inspect {
        match view.peek {
            Some(finder::Target::Resident(i)) => Some(i),
            None if view.room.is_none() && view.ferry.is_none() => Some(view.selected),
            _ => None,
        }
    } else {
        None
    };
    let fast = frame.speed > 100;
    if fast && priority.is_none() {
        return None;
    }
    let mut positions = vec![None; frame.poses.len()];
    for (figure, transform, visibility) in figures {
        if *visibility != Visibility::Hidden {
            positions[figure.0] = project(transform.translation() + Vec3::Y * 2.8);
        }
    }
    let mut placed: Vec<egui::Rect> = Vec::new();
    let mut hit = None;
    for i in priority.into_iter().chain(0..positions.len()) {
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
        if a.distance(b) > 110. {
            continue;
        }
        let (topic, source) = conversation_topic(frame, i, j);
        if let Some(words) = live_words(frame, i) {
            let (spoken, clicked) = speak(ctx, painter, frame, &positions, words, &mut placed, click);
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
        painter.rect_filled(rect, 6., C::from_rgb(24, 46, 53).gamma_multiply(opacity));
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
            let ink = C::from_rgb(255, 214, 150);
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
            painter.rect_filled(rect, 5., C::from_black_alpha(200));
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
                && speak(ctx, painter, frame, &positions, words, &mut placed, click).1
            {
                hit = Some((i, Some(words.0.id)));
            }
        }
    }
    hit
}


/// The latest gift, shared meal, or loan in the recent log. Plans do not count.
fn last_exchange(
    frame: &bridge::Frame,
    resident: usize,
) -> Option<(&'static str, usize, &'static str, usize, u64)> {
    frame.events.iter().find_map(|event| {
        use sim_core::Payload;
        let (first, second, item, for_first, for_second) = match event.payload {
            Payload::Gift {
                giver,
                receiver,
                item,
                ..
            } => (giver, receiver, item, ("Gave", "to"), ("Received", "from")),
            Payload::HarborHelp { stranded, item } if event.kind == "handoff" => (
                event.actor,
                stranded,
                item,
                ("Gave", "to"),
                ("Received", "from"),
            ),
            Payload::Shared { item, peer, .. } => (
                event.actor,
                peer,
                item,
                ("Shared", "with"),
                ("Shared", "with"),
            ),
            Payload::Object {
                item: Some(item),
                act: sim_core::ObjectAct::Lent,
                ..
            } => (
                event.actor,
                event.peer?,
                item,
                ("Lent", "to"),
                ("Borrowed", "from"),
            ),
            Payload::Object {
                item: Some(item),
                act: sim_core::ObjectAct::Returned,
                ..
            } => (
                event.actor,
                event.peer?,
                item,
                ("Returned", "to"),
                ("Got back", "from"),
            ),
            _ => return None,
        };
        if first == second {
            return None;
        }
        let ((verb, direction), peer) = if resident == first {
            (for_first, second)
        } else if resident == second {
            (for_second, first)
        } else {
            return None;
        };
        Some((verb, item, direction, peer, event.id))
    })
}



fn hobby_trial<'a>(
    data: &'a sim_core::Content,
    resident: &sim_core::Agent,
) -> Option<(&'a str, usize, u8, u64)> {
    let trial = resident.trial?;
    let hobby = data.hobby_list.get(resident.hobby?)?;
    data.people.get(trial.source)?;
    Some((&hobby.name, trial.source, trial.visits, trial.root))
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
        if let Some(site) = feed.view.construction.filter(|site| site.room == room) {
            crate::construction::frame(v, feed, site);
            v.zoom = span;
        } else {
            focus(v, room_cutaway::room_aim(&feed.data, room), span);
        }
    }
}

pub(crate) fn open_ferry_at(v: &mut View, feed: &Feed, room: usize) {
    if let Some(sailing) = feed
        .fleet
        .live
        .values()
        .find(|sailing| sailing.id.service == room)
    {
        follow_ferry(v, feed, sailing);
    } else if feed.view.ferry_launch.stopped() && room == feed.view.ferry_launch.berth {
        crate::navigation::change_camera(v, |v| {
            show_room(v, feed, room, Some(40.));
            focus(v, ferry::berth(&feed.data, &feed.fleet.piers, room), 40.);
        });
    } else {
        open_room(v, feed, room, Some(40.));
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
/// Every keyboard and mouse control in the preview, as (key, meaning) pairs.
/// The "?" tooltip in the top bar is built from this, and the README's
/// "Take the island for a spin" section lists the same rows. Keys are read in
/// `control`, `capture` (main.rs) and `cc0::apply`. Typing in a text box
/// turns the keyboard controls off.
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
    ("F12", "Save a screenshot to target/"),
    ("F9", "Switch the ground to the photo texture and back"),
    (
        "C",
        "Free camera: fly the view yourself; C returns to the overhead map",
    ),
    (
        "In free camera",
        "WASD move, Space rises and Ctrl sinks (E/Q too), hold right mouse to look or press L to keep looking, wheel sets speed, Shift is faster, Escape opens the quick menu",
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
    if let Some(activity) = feed
        .view
        .reach_power
        .repair_activity(i)
        .or_else(|| feed.view.reach_power.kitchen_activity(i))
        .or_else(|| feed.view.wastewater.repair_activity(i))
    {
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
        if let Some(bed) = pose.storm_lodging {
            match pose.act {
                Act::Sleep if pose.room == bed.room => return Some("Sleeping in storm lodging"),
                Act::Travel if pose.dest == bed.room => return Some("Walking to storm lodging"),
                _ => {}
            }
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
            ui.checkbox(&mut v.watch_whispers, "Follow and pause at each turn")
                .on_hover_text("See the first reaction, then skip waiting and stop whenever something happens.");
        }
        for c in &w.choices {
            if ui.button(&c.label).on_hover_text(&c.hint).clicked() {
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
            if free && ui.button("Watch what happens").on_hover_text(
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

/// The pots on this room's table: one line each, the whole story on demand.
fn place_kitchen(ui: &mut egui::Ui, feed: &Feed, room: usize) {
    let f = &feed.view;
    let Some((_, cards)) = f.kitchen.tables.iter().find(|(r, _)| *r == room) else {
        return;
    };
    ui.strong("On the table");
    for card in cards {
        let ink = if card.live { MINT } else { GOLD };
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(ink, &card.title);
            ui.label(format!("· {}", card.status));
        });
        if let Some(origin) = &card.origin {
            ui.weak(format!("Made with {origin}."));
        }
        egui::CollapsingHeader::new("How it got here")
            .id_salt(("pot", card.event))
            .show(ui, |ui| {
                for line in &card.story {
                    ui.label(line);
                }
            });
    }
}

fn portrait(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch, i: usize) {
    let (d, f) = (&feed.data, &feed.view);
    let a = &f.focus.1;
    let p = &d.people[i];
    if let Some(reason) = why::decision_reason(d, i, a) {
        ui.label(reason);
    }
    if !p.goal.trim().is_empty() {
        ui.label(format!("Goal · {}", p.goal));
    }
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

fn view_history_buttons(
    ui: &mut egui::Ui,
    v: &mut View,
    feed: &Feed,
    watch: &mut crate::observer::Watch,
) {
    if ui
        .add_enabled(
            v.embodiment.is_some() || !v.navigation.is_empty(),
            egui::Button::new("Back"),
        )
        .on_hover_text("Previous view or panel (Backspace)")
        .clicked()
    {
        crate::navigation::back(v, feed, watch);
    }
    if !v.forward.is_empty() && ui.button("Forward")
        .on_hover_text("Next view or panel (Shift+Backspace)")
        .clicked()
    {
        crate::navigation::forward(v, feed, watch);
    }
}

pub(crate) fn toggle_overview(v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    if v.atlas {
        crate::navigation::back(v, feed, watch);
    } else {
        crate::navigation::jump(v, watch, |v, _| frame_overview(v, feed));
    }
}

pub(crate) fn frame_overview(v: &mut View, feed: &Feed) {
    let mut min = v.focus.with_y(0.);
    let mut max = min;
    for id in 0..feed.data.settlements.len() {
        let at = center(&feed.data.rooms[feed.data.center(id)]).with_y(0.);
        min = min.min(at);
        max = max.max(at);
    }
    let extent = max - min;
    v.aim = min.midpoint(max);
    v.zoom = (extent.x.max(extent.z) * 1.35).clamp(1600., 45000.);
    v.tilt = 1.52;
    v.yaw = 0.;
    v.follow = false;
    v.atlas = true;
}

fn chart_button(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    let label = if v.atlas { "Return" } else { "Map" };
    if ui
        .button(label)
        .on_hover_text("Island overview / Return (M)")
        .clicked()
    {
        toggle_overview(v, feed, watch);
    }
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

/// The free camera's controls, its speed and height, and buttons to save a
/// photo or return, at the bottom of the window while flying.
fn free_camera_hint(ctx: &egui::Context, feed: &Feed, flight: &mut crate::free_camera::Flight) {
    let Some(fly) = flight.fly().copied() else {
        return;
    };
    let ground = crate::free_camera::floor(feed);
    let height = fly.eye.y - ground(fly.eye.x, fly.eye.z);
    egui::Area::new(egui::Id::new("free camera hint"))
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0., -14.))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(C::from_rgba_unmultiplied(18, 35, 43, 225))
                .corner_radius(egui::CornerRadius::same(6))
                .inner_margin(9)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("FREE CAMERA").color(MINT).strong());
                        ui.label(format!(
                            "{:.0} m/s · eye {:.1} m above ground · facing {:.0}°, {:+.0}°",
                            fly.speed,
                            height,
                            fly.yaw.rem_euclid(360.),
                            fly.pitch
                        ));
                    });
                    ui.label(
                        RichText::new(
                            if flight.locked() {
                                "WASD move · Space up · Ctrl down · mouse looks (L frees the pointer) · \
                                 wheel speed · Shift faster · Esc menu"
                            } else {
                                "WASD move · Space up · Ctrl down · hold right mouse to look (L keeps looking) · \
                                 wheel speed · Shift faster · Esc menu"
                            },
                        )
                        .small(),
                    );
                    ui.horizontal(|ui| {
                        if ui
                            .button("Save photo (P)")
                            .on_hover_text(
                                "Save this view without the interface, with its pose for replay",
                            )
                            .clicked()
                        {
                            flight.photo_request = true;
                        }
                        if ui
                            .button("Overhead map (C)")
                            .on_hover_text(
                                "Return to the overhead view or the camera you entered from",
                            )
                            .clicked()
                        {
                            flight.request = Some(false);
                        }
                        if let Some(path) = &flight.last_photo {
                            ui.label(RichText::new(format!("Saved {path}")).small().color(GOLD));
                        }
                    });
                });
        });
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
                .fill(C::from_rgb(18, 35, 43))
                .inner_margin(8),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("WATCHING").color(MINT).strong());
                ui.add(egui::Label::new(RichText::new(subject).strong()).truncate())
                    .on_hover_text(subject);
            });
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if watch.auto || v.follow {
                        "NOW"
                    } else {
                        "NEWS"
                    })
                    .color(GOLD)
                    .strong(),
                );
                ui.label(RichText::new(headline).size(16.));
            });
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
                if let Some(who) = watch
                    .story_person()
                    .or_else(|| v.follow.then_some(v.selected))
                {
                    if ui.link("Meet them").clicked() {
                        if watch.auto {
                            watch.stay(v, feed);
                        }
                        v.quiet_ui = false;
                        v.inspect = true;
                    }
                    if !feed.view.tales.of_person(who).is_empty()
                        && ui.link("Their stories").clicked()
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

pub fn panel(
    mut contexts: EguiContexts,
    mut feed: ResMut<Feed>,
    mut view: ResMut<View>,
    mut watch: ResMut<observer::Watch>,
    mut feedback: ResMut<feedback::Feedback>,
    camera: Single<(&Camera, &GlobalTransform), With<crate::pip::MainCam>>,
    arrivals: Option<Res<crate::landmark::Arrivals>>,
    falls: Option<Res<crate::falls::Sites>>,
    figures: Query<(&crate::scene::Figure, &GlobalTransform, &Visibility)>,
    cabinets: Option<Res<crate::power::Cabinets>>,
    mut styled: Local<bool>,
    mut reading: Local<reading::Dock>,
    mut choices: Local<Option<crate::scene_pick::Choices>>,
    mut flight: ResMut<crate::free_camera::Flight>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    if !*styled {
        *styled = true;
        ctx.style_mut(|st| {
            st.spacing.button_padding = egui::vec2(8., 3.);
            st.spacing.item_spacing = egui::vec2(7., 5.);
            let r = egui::CornerRadius::same(4);
            for w in [
                &mut st.visuals.widgets.inactive,
                &mut st.visuals.widgets.hovered,
                &mut st.visuals.widgets.active,
                &mut st.visuals.widgets.open,
            ] {
                w.corner_radius = r;
            }
            st.visuals.widgets.inactive.weak_bg_fill = C::from_rgb(33, 55, 64);
            st.visuals.widgets.hovered.weak_bg_fill = C::from_rgb(45, 74, 85);
            st.visuals.selection.bg_fill = C::from_rgb(35, 112, 125);
            st.visuals.window_corner_radius = egui::CornerRadius::same(6);
        });
    }
    let v = &mut *view;
    let (cam, transform) = *camera;
    let project = |x: Vec3| {
        cam.world_to_viewport(transform, x)
            .ok()
            .map(|p| pos2(p.x, p.y))
    };
    egui::TopBottomPanel::top("clock")
        .frame(
            egui::Frame::new()
                .fill(C::from_rgb(18, 35, 43))
                .inner_margin(9),
        )
        .show(ctx, |ui| {
            toolbar::bar(ui, v, &feed, &mut watch, &mut feedback, arrivals.as_deref(), &mut flight);
            if let Some((name, distance)) = falls.as_deref().and_then(|sites| {
                let at = v.aim.xz();
                sites
                    .landmarks()
                    .map(|(name, site)| (name, site.pool.xz().distance(at)))
                    .filter(|(_, distance)| *distance < v.span && !v.quiet_ui)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
            }) {
                ui.label(format!("Nearest waterfall · {name} · {distance:.0} m"));
            }
        });
    if flight.active() && v.embodiment.is_none() {
        free_camera_hint(ctx, &feed, &mut flight);
    }
    if v.history {
        remember_supply_story(v, &feed.view.events);
    }
    if v.quiet_ui {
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
    join::found(v, &feed, &mut watch);
    whispered::follow(v, &feed, &mut watch);
    let overview_click = reading.show(ctx, v, &mut feed, &mut watch, arrivals.as_deref(), falls.as_deref(), project);
    if !flight.active() && feed.view.whisper.watching.is_none() {
        join::invitation(ctx, v, &feed, &mut watch, project);
    }
    whispered::scene(ctx, v, &feed, project, flight.active());
    crate::rod::bank(ctx, v, &feed, project);
    join::menu(ctx, v, &feed, &mut flight);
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
    let click = ctx.input(|i| {
        if !overview_click && !v.pointer && i.pointer.primary_clicked() {
            i.pointer.interact_pos()
        } else {
            None
        }
    });
    let overlays = if v.quiet_ui { [false; 12] } else { v.options };
    let painter = ctx
        .layer_painter(egui::LayerId::background())
        .with_clip_rect(ctx.available_rect());
    let cue_hit = conversation_cues(ctx, &painter, v, &feed, &figures, project, click);
    let mut map_labels = map_labels::Labels::default();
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
                label(&painter, at, &names, C::WHITE);
            }
        }
        for (figure, transform, visibility) in &figures {
            let i = figure.0;
            if *visibility != Visibility::Hidden
                && feed.service_arrivals.contains_key(&i)
                && services::rider_pose(&feed, i).is_none()
                && let Some(at) = project(transform.translation() + Vec3::Y * 3.)
            {
                label(&painter, at, &d.people[i].name, C::WHITE);
            }
        }
    }
    if v.span < 650. {
        let capacity: usize = sim_core::inn::rooms(d).map(|r| d.rooms[r].beds.len()).sum();
        if capacity > 0
            && let Some(desk) = d.rooms.iter().find(|r| r.key == sim_core::inn::DESK)
            && let Some(at) = project(center(desk) + Vec3::Y * 9.)
        {
            let taken = f.inn_beds.iter().flatten().count();
            let full = taken >= capacity;
            let status = if full {
                "Bakery Inn · Full".to_string()
            } else {
                format!("Bakery Inn · {} of {capacity} beds free", capacity - taken)
            };
            label(&painter, at, &status, if full { GOLD } else { MINT });
        }
        for room in sim_core::inn::rooms(d).filter(|_| v.span < 160.) {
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
    if v.span < 300.
        && let Some(at) = crate::power::plant(&feed).and_then(|p| project(p + Vec3::Y * 10.))
    {
        let (status, color) = if f.reach_power.supply() == 0 {
            ("Out of fuel", GOLD)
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
                C::WHITE,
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
        && let Some(at) = project(crate::field_game::pitch(d, game.room) + Vec3::new(0., 4., -10.))
    {
        let (summary, detail) = crate::field_game::caption(d, game);
        label(&painter, at - egui::vec2(0., 9.), &summary, GOLD);
        label(&painter, at + egui::vec2(0., 9.), &detail, C::WHITE);
    }
    if !v.quiet_ui
        && v.span < 125.
        && let Some(game) = f.range_visit
        && let Some(at) = project(crate::target_range::point(d, game.room) + Vec3::Y * 3.4)
    {
        let (summary, detail) = crate::target_range::caption(d, game);
        label(&painter, at - egui::vec2(0., 9.), &summary, GOLD);
        label(&painter, at + egui::vec2(0., 9.), &detail, C::WHITE);
        if let (Some(host), Some(guest)) = (game.players[0], game.players[1])
            && let Some(last) = crate::throwing::last_turn(
                [d.people[host].name.as_str(), d.people[guest].name.as_str()],
                &game,
            )
        {
            label(&painter, at + egui::vec2(0., 27.), &last, C::WHITE);
        }
    }
    if let Some(game) = f.cups.game.as_ref()
        && v.span < 90.
        && crate::room_cutaway::framed_room(d, v, &f.poses) == Some(game.room)
        && let Some(at) = project(
            center(&d.rooms[game.room])
                + crate::scene::facing(d, game.room)
                    * Vec3::new(crate::furniture::DICE_TABLE.x, 3.1, crate::furniture::DICE_TABLE.y),
        )
    {
        let (summary, detail) = crate::dice::caption(d, game);
        label(&painter, at - egui::vec2(0., 9.), &summary, GOLD);
        label(&painter, at + egui::vec2(0., 9.), &detail, C::WHITE);
    }
    if let Some(game) = f.table_game
        && v.span < 90.
        && crate::room_cutaway::framed_room(d, v, &f.poses) == Some(game.room)
        && let Some(at) = project(crate::table_game::point(d, game.room, Vec3::Y * 3.1))
    {
        let (summary, detail) = crate::table_game::caption(d, game);
        label(&painter, at - egui::vec2(0., 9.), &summary, GOLD);
        label(&painter, at + egui::vec2(0., 9.), &detail, C::WHITE);
    }
    if !v.quiet_ui && v.roads {
        let mut hover = None;
        let mut closest = 12.;
        let mut busy = 0;
        let mut repairs = 0;
        let mut worn = 0;
        let mut trails = 0;
        let mut longest = 0;
        for (id, edge) in d.streets().iter().enumerate() {
            let s = f.surfaces[id];
            repairs += s.repairs;
            if edge.road && s.wear >= 55 {
                worn += 1;
            }
            if !edge.road && s.tread >= 20 {
                trails += 1;
            }
            if s.passes > longest {
                longest = s.passes;
                busy = id;
            }
            let (Some(a), Some(b)) = (project(world(edge.a)), project(world(edge.b))) else {
                continue;
            };
            let tint = if edge.road {
                if s.wear >= 55 {
                    C::from_rgb(244, 115, 74)
                } else {
                    C::from_rgb(201, 207, 200)
                }
            } else if s.tread >= 20 {
                GOLD
            } else {
                C::from_rgb(99, 127, 95)
            };
            painter.line_segment(
                [a, b],
                (
                    if edge.road {
                        3.
                    } else {
                        1. + s.tread as f32 / 80.
                    },
                    tint,
                ),
            );
            if let Some(pt) = ctx.pointer_hover_pos() {
                let line = b - a;
                let dist = pt.distance(
                    a + line * ((pt - a).dot(line) / line.length_sq().max(0.01)).clamp(0., 1.),
                );
                if dist < closest {
                    closest = dist;
                    hover = Some(id);
                }
            }
        }
        if !d.streets().is_empty() {
            let id = hover.unwrap_or(busy);
            let edge = &d.streets()[id];
            let s = f.surfaces[id];
            if let (Some(a), Some(b)) = (project(world(edge.a)), project(world(edge.b))) {
                painter.line_segment([a, b], (4., MINT));
            }
            egui::Window::new("Roads and trails")
                .resizable(false)
                .default_pos(pos2(16., 96.))
                .show(ctx, |ui| {
                    ui.label(format!("Both villages   /   {trails} worn trail sections"));
                    ui.label(format!("{worn} awaiting repair   /   {repairs} patched"));
                    ui.colored_label(GOLD, "Gold trail   /   rust damaged road");
                    ui.separator();
                    ui.colored_label(
                        MINT,
                        format!("{}   /   #{}", d.settlements[edge.town].name, id + 1),
                    );
                    ui.label(format!("{} passages   /   {} today", s.passes, s.today));
                    ui.label(if edge.road {
                        format!("Road wear {}%   /   {} repairs", s.wear, s.repairs)
                    } else {
                        format!("Trail compaction {}%", s.tread)
                    });
                    ui.weak("Hover a section to inspect it");
                });
        }
    }
    let cutaway_room = room_cutaway::framed_room(d, v, &f.poses);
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
                label(&painter, at, name, C::WHITE);
            }
            if let Some(at) = d
                .door(room)
                .and_then(|door| project(world(door) + Vec3::Y * 0.3))
            {
                let admits = d.can_enter(v.selected, room);
                let ink = if admits { MINT } else { GOLD };
                painter.circle_filled(at, 5., C::from_black_alpha(220));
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
        crate::scene_pick::room(d, ray, v.floor, v.roofs, cutaway_room)
    });
    let room_hit = pointed_room.filter(|_| click.is_some());
    for (j, r) in d.rooms.iter().enumerate() {
        if r.z > 0. && v.floor == 0 {
            continue;
        }
        let p = center(r);
        let Some(c) = project(p) else { continue };
        if v.span < 180.
            && (v.room == Some(j) || overlays[2])
            && f.cold_stores[j].is_some()
            && let Some(at) = project(crate::power::fridge(&feed, j) + Vec3::Y * 4.)
        {
            let cafe = r.key == sim_core::power::CAFE;
            let (supply, cold) = f.reach_power.cold_store(cafe);
            if cafe || supply == "unpowered" {
                let status = match (supply, cold) {
                    ("unpowered", true) => "holding cold",
                    ("unpowered", false) => "warm",
                    ("priority generator circuit", true) => "on backup",
                    (_, true) => "cold",
                    (_, false) => "cooling",
                };
                let appliance = if cafe { "Cold store" } else { "Fridge" };
                label(
                    &painter,
                    at,
                    &format!("{appliance} · {status}"),
                    if supply == "unpowered" { GOLD } else { MINT },
                );
            }
        }
        if v.span < 300.
            && (v.room == Some(j) || overlays[2])
            && let Some(state) = crate::power::room_state(&feed, j, feeder_repair.is_some())
            && let Some(at) = project(p + Vec3::Y * 12.)
        {
            let status = crate::power::room_label(&feed, j, state);
            label(
                &painter,
                at,
                &format!("{} · {status}", r.name),
                if state.interrupted() { GOLD } else { MINT },
            );
            if let Some((i, duty)) = f.poses.iter().enumerate().find_map(|(i, a)| {
                (a.room == j && a.act == sim_core::Act::Work)
                    .then_some(a.duty)
                    .flatten()
                    .map(|k| (i, &d.duties[k]))
            }) {
                label(
                    &painter,
                    at + egui::vec2(0., 17.),
                    &format!("{} · {}", d.people[i].name, duty.name),
                    C::WHITE,
                );
            }
        }
        if overlays[0] && d.district(r.parent) == d.district(j) && j != r.parent {
            for pair in d.leg(j, r.parent).points().windows(2) {
                if let (Some(a), Some(b)) = (project(world(pair[0])), project(world(pair[1]))) {
                    painter.line_segment([a, b], (1.3, BLUE));
                }
            }
        }
        let corners = [(-1., -1.), (-1., 1.), (1., 1.), (1., -1.)]
            .into_iter()
            .filter_map(|(x, z)| {
                project(
                    p + facing(d, j)
                        * Vec3::new(x * r.width as f32 / 2., 0., z * r.depth as f32 / 2.),
                )
            })
            .collect::<Vec<_>>();
        if corners.len() == 4 {
            if overlays[1] || overlays[2] || v.room == Some(j) {
                let fill = if overlays[1] && d.can_enter(v.selected, j) {
                    C::from_rgba_unmultiplied(66, 218, 177, 75)
                } else {
                    C::TRANSPARENT
                };
                painter.add(egui::Shape::convex_polygon(
                    corners,
                    fill,
                    (1.5, if v.room == Some(j) { GOLD } else { MINT }),
                ));
            }
        }
        if r.key == "kitt-ferry"
            && v.span <= 220.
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
            label(&painter, at + egui::vec2(0., 19.), &outlook, C::WHITE);
            if let Some(passenger) = f.poses.iter().position(|pose| pose.ferry_lookout_waiting) {
                let name = &d.people[passenger].name;
                label(
                    &painter,
                    at + egui::vec2(0., 38.),
                    &format!("{name} is waiting to board"),
                    C::WHITE,
                );
            }
        }
        if r.key == "kitt-weather-hut"
            && v.span <= 220.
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
            label(&painter, at + egui::vec2(0., 19.), &status, C::WHITE);
        }
        if let Some(wash) = f.wash_house.filter(|w| w.room == j)
            && (v.span <= 220. || (wash.outflow_closed && v.span <= 420.))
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
            let ink = if wash.hot || closed || wash.outflow_closed {
                GOLD
            } else {
                MINT
            };
            let status = if wash.outflow_closed {
                "Closed · outflow backed up".into()
            } else if closed {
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
                label(&painter, at + egui::vec2(0., 38.), &supply, C::WHITE);
            }
        }
        if let Some(water) = f
            .wash_house
            .and_then(|wash| wash.water)
            .filter(|w| w.source == j)
            && v.span <= 220.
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
            let tint = if status.contains("stopped") {
                GOLD
            } else {
                C::WHITE
            };
            label(&painter, at, &title, MINT);
            label(&painter, at + egui::vec2(0., 19.), &status, tint);
        }
        if v.span <= 150.
            && let Some(counter) = f.salt_counter.filter(|counter| counter.room == j)
            && let Some(at) = project(p + Vec3::Y * 3.)
        {
            let ink = if counter.bags == 0 { GOLD } else { MINT };
            label(&painter, at, &salt_status(d, f, counter), ink);
        }
        if overlays[11]
            && let Some(heat) = f.room_heat[j]
        {
            let ink = if heat.celsius < 17 { BLUE } else { GOLD };
            label(
                &painter,
                c,
                &format!("{} · {}°C", r.name, heat.celsius),
                ink,
            );
        }
        if overlays[3]
            && let Some(door) = d.door(j).and_then(|xyz| project(world(xyz)))
        {
            painter.circle_filled(door, 4., GOLD);
        }
        if overlays[2] && !(v.floor > 0 && d.rooms.iter().any(|x| x.parent == j && x.z > r.z)) {
            label(&painter, c, &format!("{}  {}", j, r.name), C::WHITE)
        }
        if overlays[7] {
            for (k, o) in d.objects.iter().enumerate().filter(|(_, o)| o.room == j) {
                label(
                    &painter,
                    c,
                    &format!("{}  {}/{}", o.name, f.seats[k], o.slots),
                    MINT,
                )
            }
        }
    }
    // Project the hull centreline so the bow and stern are clickable too.
    let mut boat_hit = None;
    for s in feed.fleet.live.values() {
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
    let cabinet = click.or_else(|| ctx.pointer_hover_pos())
        .filter(|_| !v.pointer && !overview_click && v.span < 150.)
        .and_then(|at| {
            let ray = cam.viewport_to_world(transform, Vec2::new(at.x, at.y)).ok()?;
            Some((at, cabinets.as_ref()?.pick(ray)?))
        });
    let choosing = !flight.active() && ctx.input(|i| i.pointer.secondary_clicked());
    let mut people = Vec::new();
    let mut nearest = 1.;
    let mut hit = None;
    let mut hover_anchor = None;
    let mut supply = None;
    for (i, a) in f.poses.iter().enumerate() {
        if !d.people[i].is_active() {
            continue;
        }
        let pos = location(&feed, i);
        let tending_lamp = crate::landmark::tending_lamp(d, a, i);
        if pos.y > 3.9 && v.floor == 0 && !tending_lamp {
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
        let diagnostics = overlays[8] || overlays[10];
        let logistics = supply.is_none()
            && (f.freight.iter().any(|truck| truck.driver == Some(i))
                || (v.span <= 120. && f.services.iter().any(|vehicle| vehicle.driver == Some(i)))
                || a.order.is_some_and(|trip| trip.lifted != u64::MAX));
        let show_supply = !overlays[2]
            && painter.clip_rect().contains(c)
            && ((selected && (v.follow || v.inspect))
                || (!v.follow && logistics && v.span <= 120.));
        let on_trade_shift = f.second_trades.iter().any(|frame| {
            let t = &frame.trade;
            t.worker == i
                && t.ended.is_none()
                && ((a.act == Act::Work && a.room == t.host)
                    || (a.act == Act::Travel && a.dest == t.host))
        });
        let show_trade = !overlays[2]
            && painter.clip_rect().contains(c)
            && ((selected && (v.follow || v.inspect))
                || (!v.follow
                    && !v.inspect
                    && (120. ..220.).contains(&v.span)
                    && supply.is_none()
                    && on_trade_shift));
        let show_lost = !overlays[2]
            && painter.clip_rect().contains(c)
            && ((selected && (v.follow || v.inspect))
                || (!v.follow && !v.inspect && v.span > 120. && supply.is_none()));
        let assist = a.voyage.and_then(|voyage| {
            f.boat_assists.iter().find_map(|call| {
                let status = if matches!(call.latest.payload, sim_core::Payload::BoatAssist { occupant, .. } if occupant == i) {
                    (!call.repaired).then_some("Stopped offshore")
                } else if call.responder == Some((i, voyage.boat)) {
                    (!call.repaired && !voyage.underway()).then_some("Mending the stopped boat")
                } else {
                    return None;
                };
                let caption = f.voyage_caption(d, &voyage);
                Some(match status {
                    Some(status) => format!("{caption} · {status}"),
                    None => caption,
                })
            })
        });
        let swim_caption = a
            .swim
            .map(|swim| swim.phase.caption())
            .or(a.angling.filter(|g| !g.held).map(|g| g.phase.caption()));
        let clinic_caption = a.clinic.map(sim_core::ClinicRole::caption);
        let air_caption = a.air_trip.and_then(sim_core::TripStage::caption);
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
        let story_caption = a
            .visitor_story
            .map(|(_, _, slot)| {
                if slot == 0 {
                    "Telling a story about the trip"
                } else {
                    "Listening to the visitor's story"
                }
            })
            .or_else(|| {
                a.visitor_story_walk
                    .map(|_| "Going to hear the visitor again")
            });
        let lamp_caption = tending_lamp.then_some("Tending the lamp");
        let activity_badge = if let Some(status) = assist
            .as_deref()
            .or(a.icon_charge_caption)
            .or(swim_caption)
            .or(air_caption)
            .or(clinic_caption)
            .or(water_caption)
            .or(lamp_caption)
            .or(story_caption)
            && !overlays[2]
            && (assist.is_some()
                || subject
                || v.span < 120.
                || ((water_caption.is_some()
                    || swim_caption.is_some()
                    || tending_lamp
                    || story_caption.is_some())
                    && v.span <= 220.))
            && painter.clip_rect().contains(c)
        {
            map_labels
                .draw(
                    &painter,
                    c - egui::vec2(0., 17.),
                    &format!("{} · {status}", d.people[i].name),
                    if assist.is_some() { GOLD } else { MINT },
                )
                .is_some()
        } else {
            false
        };
        let caption = show_supply
            .then(|| supply_caption(d, f, &feed.fleet, i))
            .flatten()
            .or_else(|| {
                let lesson = a.chisel_lesson.filter(|lesson| !lesson.mentor)?;
                (!overlays[2] && v.span < 80. && painter.clip_rect().contains(c))
                    .then(|| (lesson.caption(d), d.rooms[a.room].name.clone()))
            })
            .or_else(|| show_trade.then(|| trade_caption(d, f, i)).flatten())
            .or_else(|| {
                (!overlays[2] && v.span < 120. && painter.clip_rect().contains(c))
                    .then(|| {
                        a.family_care
                            .map(|child| {
                                (
                                    format!("Caring for {}", d.people[child].name),
                                    d.rooms[a.room].name.clone(),
                                )
                            })
                            .or_else(|| harbor_help_caption(d, f, i))
                            .or_else(|| birthday_caption(d, f, i))
                    })
                    .flatten()
            })
            .or_else(|| show_lost.then(|| lost_caption(d, f, i)).flatten())
            .or_else(|| show_lost.then(|| inquiry_caption(d, f, i)).flatten());
        let marked = activity_badge || caption.is_some();
        if let Some((load, leg)) = caption {
            supply = Some((c, format!("{}\n{load}\n{leg}", d.people[i].name)));
        }
        let line = |p, col| {
            if let Some(b) = project(p) {
                painter.line_segment([c, b], (1.3, col));
            }
        };
        if overlays[4] && a.room != a.dest {
            line(center(&d.rooms[a.dest]), GOLD)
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
        if local_walk && !overlays[5] {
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
        if overlays[5] || (selected && d.people[i].needs_step_free_path && a.act == Act::Travel) {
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
        if overlays[6]
            && let Some(j) = a.partner
        {
            line(location(&feed, j), C::LIGHT_GREEN)
        }
        if selected && overlays[9] {
            for (&j, b) in &f.focus.1.bonds {
                line(
                    location(&feed, j),
                    if b.trust < 0 { C::LIGHT_RED } else { MINT },
                )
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
            && !overlays[2]
            && let Some(plate) = a.plate
        {
            let story = sim_core::plate::plate_story(d, i, &plate);
            label(&painter, at + egui::vec2(0., 12.), &story.headline, GOLD);
        }
        let visible_in_cutaway = crate::roof_cutaway::same_building(d, cutaway_room, a.room);
        if let Some(at) = probe.filter(|_| {
            subject || diagnostics || (v.span < 180. && (visible || visible_in_cutaway))
        }) {
            let height = if d.people[i].machine.is_some() { 9. }
                else if d.people[i].born_at.is_some() { 0.9 }
                else if a.act == Act::Sleep { 0.7 }
                else { 1.85 };
            let foot = project(pos).unwrap_or(c);
            let head = project(pos + Vec3::Y * height).unwrap_or(c);
            let radius = project(pos + transform.right().as_vec3() * (height * 0.21))
                .map_or(10., |edge| edge.distance(foot));
            let dist = crate::scene_pick::body(at, foot, head, radius)
                .min(dish.map_or(f32::MAX, |dish| dish.distance(at) / 13.));
            if choosing && dist < 1. {
                people.push((dist, i));
            }
            if dist < nearest {
                nearest = dist;
                hit = Some(i);
                hover_anchor = Some((head, subject || marked || diagnostics));
            }
        }
        if subject && !marked {
            painter.circle_stroke(c, 10., (2., GOLD));
        }
        if v.span > 120. && (diagnostics || subject || assist.is_some()) {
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
        if !overlays[2] && !marked && (diagnostics || subject) {
            let mut txt = if overlays[8] || subject {
                d.people[i].name.clone()
            } else {
                String::new()
            };
            if overlays[10] {
                if !txt.is_empty() {
                    txt.push_str(" · ");
                }
                let activity = transit_activity(&feed, i)
                    .or_else(|| crate::activity::pastime(d, a).map(|h| h.name.as_str()))
                    .unwrap_or_else(|| why::act_word(a.act));
                txt.push_str(activity)
            }
            if v.span < 80.
                && crate::dining_settle(&feed, a).is_some_and(|settle| settle > 0.)
                && let Some(chair) = project(pos + Vec3::Y * crate::furniture::CHAIR_CUSHION)
            {
                painter.line_segment([c - egui::vec2(0., 8.), chair], (1., GOLD));
            }
            let ink = if subject { GOLD } else { C::WHITE };
            let at = c - egui::vec2(0., 17.);
            if subject && !diagnostics {
                map_labels.resident(&painter, at, &feed, i);
            } else {
                map_labels.draw(&painter, at, &txt, ink);
            }
        }
    }
    if let Some((at, text)) = supply {
        draw_supply_caption(&painter, at, text);
    }
    let commission_vehicle = f.cart_freight.as_ref().and_then(|order| {
        let truck = f.freight.iter().find(|t| t.market == order.workshop)?;
        let (at, _) = freight::vehicle_pose(&feed, truck);
        let center = project(at + Vec3::Y)?;
        if !v.quiet_ui && truck.units > 0 {
            label(
                &painter,
                center - egui::vec2(0., 18.),
                &format!("Wheelset · #{}", order.order),
                GOLD,
            );
        }
        click
            .filter(|at| at.distance(center) < 15.)
            .map(|_| (order, truck))
    });
    if choosing && let Some(at) = probe {
        let generator = v.span < 150. && cam.viewport_to_world(transform, Vec2::new(at.x,at.y))
            .is_ok_and(|ray| crate::power::hits_housing(&feed, ray));
        if !people.is_empty() || pointed_room.is_some() || cabinet.is_some() || generator {
            people.sort_by(|a, b| a.0.total_cmp(&b.0));
            *choices = Some(crate::scene_pick::Choices {
                at, people, room: pointed_room, cabinet: cabinet.map(|(_, j)| j), generator,
            });
            return Ok(());
        }
    }
    if let Some((resident, source)) = cue_hit {
        v.quiet_ui = false;
        navigation::go(
            v,
            &feed,
            &mut watch,
            navigation::Destination::Inspect(finder::Target::Resident(resident)),
            navigation::Source::Scene,
        );
        if let Some(source) = source {
            v.history = true;
            v.visit_event(source);
        }
        return Ok(());
    }
    if let (Some(i), Some((head, labelled))) = (hit, hover_anchor) {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        if !labelled && !overlays[2] {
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
    } else if let Some(room) = pointed_room
        && !d.rooms[room].outdoor
        && v.span < 180.
        && !crate::roof_cutaway::same_building(d, cutaway_room, room)
        && let Some(at) = probe
    {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        let name = &d.rooms[room].name;
        label(&painter, at - egui::vec2(0., 22.), &format!("Look inside · {name}"), MINT);
    }
    // A hover probe must never initiate navigation.
    let hit = hit.filter(|_| click.is_some());
    let generator_hit = click.filter(|_| v.span < 150.).and_then(|at| {
        let ray = cam
            .viewport_to_world(transform, Vec2::new(at.x, at.y))
            .ok()?;
        crate::power::hits_housing(&feed, ray)
            .then(|| crate::spirit::Subject::Generator.inspector(&feed))
    });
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
    } else if let Some((order, truck)) = commission_vehicle {
        open_cart_order(v, f, order);
        truck
            .driver
            .map(|id| navigation::Destination::Inspect(finder::Target::Resident(id)))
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

fn vessel_condition(d: &sim_core::Content, boat: &sim_core::ThingRecord) -> String {
    let kind = &d.thing_kinds[boat.kind];
    let mut details: Vec<_> = boat
        .defects
        .iter()
        .filter_map(|&(fault, _)| kind.faults.get(fault))
        .map(|fault| fault.name.as_str())
        .collect();
    if boat.left <= 0 {
        details.insert(0, "Spent");
    }
    if details.is_empty() {
        return format!(
            "{}% condition",
            (100 * boat.left / kind.durability.max(1)).clamp(0, 100)
        );
    }
    details.join(", ")
}


/// Show a shared moment once, rather than putting two identical actions in a roster.
fn live_room_moments(
    data: &sim_core::Content,
    frame: &bridge::Frame,
    room: usize,
) -> Vec<(usize, &'static str, Option<usize>)> {
    let mut moments = Vec::new();
    for person in data.active_residents() {
        let i = person.id;
        let pose = &frame.poses[i];
        if pose.room != room || pose.act == Act::Travel {
            continue;
        }
        if let Some(child) = pose.family_care {
            let verb = if frame.poses[child].act == Act::Personal {
                "is playing with"
            } else {
                "is caring for"
            };
            moments.push((i, verb, Some(child)));
        } else if person.born_at.is_some() {
            let verb = match pose.act {
                Act::Personal => "is playing on the floor",
                Act::Rest => "is awake on the floor",
                _ => "is resting in bed",
            };
            moments.push((i, verb, None));
        } else if let Some((_, peer)) = social_partner(frame, i) {
            if i < peer {
                let verb = if pose.act == Act::Talk {
                    "are talking"
                } else {
                    "are working on a favor"
                };
                moments.push((i, verb, Some(peer)));
            }
        } else {
            let verb = match pose.act {
                Act::Service => "is recharging",
                Act::Wake => "is waking up",
                Act::Sleep => "is asleep",
                Act::Eat => "is eating",
                Act::Work => "is working",
                Act::Rest if pose.hall_warming => "is warming up indoors",
                Act::Rest if pose.hall_chair.is_some() => "is taking a seated break",
                Act::Rest => "is resting",
                Act::Personal => "has time to themselves",
                Act::Talk => "is talking",
                Act::Assist => "is helping out",
                Act::Wait => "is waiting",
                Act::MendBoat => "is mending a skiff",
                Act::Fetch | Act::Supply => "is on an errand",
                Act::Travel => unreachable!(),
            };
            moments.push((i, verb, None));
        }
    }
    moments.sort_by_key(|(i, _, peer)| {
        let priority = match (peer.is_some(), frame.poses[*i].act) {
            (true, _) => 0,
            (_, Act::Talk | Act::Assist | Act::Work | Act::Eat | Act::Service) => 1,
            (_, Act::Sleep | Act::Wait) => 3,
            _ => 2,
        };
        (priority, *i)
    });
    moments
}


fn follow_command(seed: u64, minute: u64, name: &str) -> String {
    // Keep the name literal inside shell double quotes.
    let name = name
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('$', "\\$")
        .replace('`', "\\`");
    format!(r#"cargo run -p sim_cli -- --seed {seed} --until {minute} --follow "{name}""#)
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
        if ui.button("Stop following ferry").clicked() {
            v.release_follow();
            v.peek_ferry = Some(id);
        }
    } else if ui.button("Follow ferry").clicked() {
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

fn place_service(ui: &mut egui::Ui, feed: &Feed, room: usize) {
    use sim_core::{AirDisruption, Availability, CounterFallback, Payload, ServiceReason};
    let d = &feed.data;
    let f = &feed.view;
    if d.rooms[room].key == "outpost-old-airstrip"
        && let Some((flight, stock)) = f.air_service
    {
        ui.label("Mainland freight shuttle · daily at 10:00");
        ui.label(format!("Rye flour at the pickup shelf · {stock} sacks"));
        if let Some(start) = flight.dispatched {
            let elapsed = f.minute.saturating_sub(start);
            let status = match flight.disruption() {
                AirDisruption::Delayed
                    if f.minute / 1440 == start / 1440
                        && f.minute % 1440 < sim_core::AirService::RETRY_MINUTE =>
                {
                    "Delayed · waiting at the mainland depot until 14:59".into()
                }
                AirDisruption::Delayed => {
                    "Delayed · the flour stayed at the mainland depot today".into()
                }
                AirDisruption::Diverted => {
                    "Diverted · the shuttle turned back with the flour".into()
                }
                AirDisruption::Incident if flight.responding() => {
                    "Accident · the strip crew reached the runway".into()
                }
                AirDisruption::Incident => {
                    "Accident · runway closed and the strip crew called".into()
                }
                AirDisruption::None => match elapsed {
                    0..=9 => "The freight plane is arriving".into(),
                    10..=11 => "The freight plane is parked for unloading".into(),
                    12..=24 => format!("Unloaded {} sacks of rye flour", flight.unloaded),
                    25..=49 => format!(
                        "Returning to the mainland depot with {} sacks",
                        sim_core::AirService::LOAD - flight.unloaded
                    ),
                    _ => format!(
                        "The return flight reached the mainland depot with {} sacks",
                        flight.returned
                    ),
                },
            };
            ui.label(status);
        }
        for &(who, trip) in &f.air_trips {
            use sim_core::TripStage;
            let name = &d.people[who].name;
            let line = match trip.stage {
                TripStage::Booked => format!("{name} · booked on the next shuttle out"),
                TripStage::Waiting => format!("{name} · waiting to board"),
                TripStage::Away => format!("{name} · on the mainland, due back by shuttle"),
                TripStage::Stranded => format!("{name} · aboard the accident, waiting for help"),
            };
            ui.colored_label(
                if trip.stage == TripStage::Stranded {
                    GOLD
                } else {
                    MINT
                },
                line,
            );
        }
    }
    let meals = f.meal_availability.iter().map(|entry| (true, entry));
    let ferries = f.ferry_availability.iter().map(|entry| (false, entry));
    for (meal, &(id, answer)) in meals.chain(ferries) {
        if id != room {
            continue;
        }
        let (ink, line) = match answer {
            Availability::Available if meal => (MINT, "Serving meals".into()),
            Availability::Available => (MINT, "Ferry crossing available".into()),
            Availability::Queueable { retry } => (
                GOLD,
                format!(
                    "Ferry full · next chance to board at {}",
                    crate::chronicle::clock(retry)
                ),
            ),
            Availability::Unavailable(reason) => (GOLD, reason.describe(d)),
            Availability::Unknown => (GOLD, "Service status unknown".into()),
        };
        ui.colored_label(ink, line);
        if meal
            && let Availability::Unavailable(ServiceReason::NoStaff | ServiceReason::NoStock) =
                answer
            && let Some((actor, destination)) = f.events.iter().find_map(|event| {
                if f.minute.saturating_sub(event.time) > 60 {
                    return None;
                }
                let Payload::Decision(plan) = &event.payload else {
                    return None;
                };
                let counter = match plan.why.as_ref()?.counter_fallback? {
                    CounterFallback::Shut(k)
                        if answer == Availability::Unavailable(ServiceReason::NoStaff) =>
                    {
                        k
                    }
                    CounterFallback::SoldOut(k)
                        if answer == Availability::Unavailable(ServiceReason::NoStock) =>
                    {
                        k
                    }
                    _ => return None,
                };
                (plan.act == Act::Eat && d.objects[counter].room == room)
                    .then_some((event.actor, plan.to))
            })
        {
            ui.label(format!(
                "{} chose {} for a meal instead.",
                d.people[actor].name, d.rooms[destination].name
            ));
        }
    }
}

/// The plain word for a wind on the hut's dial.
fn wind_word(kmh: u64) -> &'static str {
    match kmh {
        0..=5 => "calm",
        6..=19 => "light wind",
        20..=38 => "fresh wind",
        39..=61 => "strong wind",
        _ => "gale",
    }
}

/// What the observer on "Taking the tide" has read off the staff. The water
/// on the board is the kernel's tide at the moment they reached the staff
/// (`landmark::staff_reading`); before they get there nothing is read yet.
fn tide_reading(ui: &mut egui::Ui, feed: &Feed, pose: &crate::bridge::Pose) {
    use crate::landmark::{ROUND_WALK, round_progress, staff_reading};
    if round_progress(feed, pose) < ROUND_WALK {
        ui.weak("Walking down to the staff; nothing read yet");
        return;
    }
    let span = pose.end.saturating_sub(pose.start) as f64;
    let at = pose.start + (span * ROUND_WALK).round() as u64;
    let level = staff_reading(at);
    let trend = if staff_reading(at + 5) >= level {
        "rising"
    } else {
        "falling"
    };
    let mean = level - crate::landmark::STAFF_DATUM;
    let side = if mean >= 0. { "above" } else { "below" };
    ui.label(format!(
        "Read off the staff at {}: water at {level:.2} m on the board, {trend} ({:.2} m {side} mean sea)",
        crate::chronicle::clock(at),
        mean.abs()
    ));
}

/// The Kittiwake weather hut as an observation station: which part of the
/// hut is which, what the observer is doing in it now, what the gauges read
/// and the reading the observer last posted for the ferry. Every value comes
/// from the frame the simulation wrote; nothing here works out weather.
fn weather_station(ui: &mut egui::Ui, feed: &Feed, room: usize) {
    use crate::furniture::WEATHER_HUT;
    let (d, f) = (&feed.data, &feed.view);
    if d.rooms[room].key != WEATHER_HUT {
        return;
    }
    ui.label("Observation room · recording console, log desk and chart board");
    ui.weak("Instrument bay · service bench and spares shelf behind the partition");
    let observer = d.people.iter().find(|person| person.job == room);
    let on_duty = observer.and_then(|person| {
        let pose = f.poses.get(person.id)?;
        (pose.room == room && pose.act == Act::Work).then_some((person, pose.duty?))
    });
    match on_duty {
        Some((person, duty)) => {
            let duty = &d.duties[duty];
            let place = match duty.key.as_str() {
                "kitt-weather-hut-glass" => "at the recording console",
                "kitt-weather-hut-radio" => "at the log desk",
                "kitt-weather-hut-instruments" => "in the instrument bay",
                "kitt-weather-hut-mast" => "out at the windsock mast",
                "kitt-weather-hut-tide" => "at the tide staff on Kittiwake strand",
                _ => "in the hut",
            };
            ui.colored_label(
                MINT,
                format!(
                    "Now: {} · {} {place}",
                    person.name,
                    duty.name.to_lowercase()
                ),
            );
            if duty.key == crate::landmark::TIDE_DUTY
                && let Some(pose) = f.poses.get(person.id)
            {
                tide_reading(ui, feed, pose);
            }
        }
        None => {
            let name = observer.map_or("The observer", |person| person.name.as_str());
            ui.label(format!(
                "Now: {name} is not on watch; the gauges run unread"
            ));
        }
    }
    let w = &f.weather;
    let mut sky = vec![format!("{}°C", w.celsius)];
    if w.precip {
        sky.push("precipitation".into());
    }
    if w.fog {
        sky.push("fog".into());
    }
    ui.label(format!(
        "Gauges: {} km/h, {} · {}",
        w.wind_kmh,
        wind_word(w.wind_kmh),
        sky.join(", ")
    ));
    let limit = d
        .rooms
        .iter()
        .find(|r| r.key == "kitt-ferry")
        .and_then(|r| r.ferry.as_ref())
        .map(|service| service.max_wind_kmh);
    match (f.kittiwake_outlook_kmh, f.kittiwake_outlook_post) {
        (Some(wind), Some((who, at))) => {
            let verdict = match limit {
                Some(limit) if wind > limit => {
                    format!("over the ferry's {limit} km/h limit: passengers wait ashore")
                }
                Some(limit) => format!("within the ferry's {limit} km/h limit"),
                None => String::new(),
            };
            ui.colored_label(
                if limit.is_some_and(|limit| wind > limit) {
                    GOLD
                } else {
                    MINT
                },
                format!(
                    "Logged {}: {} posted {wind} km/h ({}) · {verdict}",
                    crate::chronicle::clock(at),
                    d.people[who].name,
                    wind_word(wind)
                ),
            );
        }
        (Some(wind), None) => {
            ui.label(format!("Posted ferry outlook · {wind} km/h"));
        }
        (None, _) => {
            ui.colored_label(
                GOLD,
                "No reading posted for this bulletin yet · ferry passengers go by the sky",
            );
        }
    }
}

/// Relay Yard and the Workshop as the feeder record left them. The live grid
/// says what is true now; the recorded outage says what happened, and its link
/// opens the Log's cause chain through navigation, so Back returns here.
fn feeder_record(
    ui: &mut egui::Ui,
    v: &mut View,
    feed: &Feed,
    watch: &mut observer::Watch,
    room: usize,
) {
    use crate::chronicle::clock;
    let Some(story) = observer::power_story::read(feed) else {
        return;
    };
    if room != story.site && room != story.workshop {
        return;
    }
    let workshop = &feed.data.rooms[story.workshop].name;
    if story.powered_now {
        ui.colored_label(MINT, format!("Now: the {workshop} feeder is live"));
    } else {
        ui.colored_label(GOLD, format!("Now: the {workshop} feeder is out"));
    }
    let outage = story.outage();
    let latest = story.latest();
    ui.weak(format!(
        "Then, {}: the feeder failed. Recorded since: {} step{}, latest {} ({}). {} shift{} changed because of it.",
        clock(outage.time),
        story.steps.len(),
        if story.steps.len() == 1 { "" } else { "s" },
        latest.kind,
        clock(latest.time),
        story.shifts.len(),
        if story.shifts.len() == 1 { "" } else { "s" },
    ));
    if ui
        .link("Trace the outage in the Log")
        .on_hover_text("Open the latest step with what led to it, back to the outage.")
        .clicked()
    {
        crate::navigation::go(
            v,
            feed,
            watch,
            crate::navigation::Destination::Chronicle(crate::chronicle::Page::Event(latest.id)),
            crate::navigation::Source::Scene,
        );
    }
}

fn place_account(ui: &mut egui::Ui, feed: &Feed, room: usize, selected: usize) {
    use crate::chronicle::clock;
    let accounts = &feed.view.chronicle.accounts;
    if let Some(account) = accounts.rooms.get(&room) {
        for line in account.summary() {
            ui.label(line);
        }
        if let Some(moment) = &account.naming_example {
            ui.strong("Behind the name");
            ui.label(format!("{} · {}", clock(moment.time), moment.sentence));
        }
        if !account.latest.is_empty() {
            ui.collapsing("Latest remembered moments", |ui| {
                for moment in &account.latest {
                    let text = if moment.mark == sim_core::Mark::First && !moment.detail.is_empty()
                    {
                        format!(
                            "{} · {}",
                            feed.data.people[moment.actor].name, moment.detail
                        )
                    } else {
                        moment.sentence.clone()
                    };
                    ui.label(format!("{} · {text}", clock(moment.time)));
                }
            });
        }
    } else {
        ui.weak("No place history recorded yet.");
    }
    if let Some(association) = accounts.association(&feed.data, selected, room) {
        ui.weak(association);
    }
}

/// Who a garment's size is cut for, from its authored fit.
fn garment_sizing(g: &sim_core::Garment) -> String {
    let any = |list: &[String], what: &str| {
        if list.is_empty() {
            format!("any {what}")
        } else {
            format!("{} {what}", list.join("/"))
        }
    };
    let tail = match g.tail.as_str() {
        "thick" => "room for a thick tail",
        "slender" => "a slender tail slit",
        _ => "no tail opening",
    };
    format!(
        "{}, {}, {tail}",
        any(&g.statures, "height"),
        any(&g.builds, "build")
    )
}

/// The outfitter's coat rail: what hangs there now by label and size, and
/// the last sales off it, each linked to its record. Empty rooms show nothing.
fn coat_rail(ui: &mut egui::Ui, v: &mut View, watch: &mut observer::Watch, feed: &Feed, j: usize) {
    let (d, f) = (&feed.data, &feed.view);
    let on_rail: Vec<_> = f
        .storied_objects
        .iter()
        .filter(|thing| {
            matches!(thing.place, sim_core::Place::Stored(c) if d.containers[c].room == Some(j))
                && thing
                    .item
                    .is_some_and(|item| d.items[item].garment.is_some())
        })
        .collect();
    let sales: Vec<_> = f
        .events
        .iter()
        .rev()
        .filter(|e| e.room == j && e.kind == "sale")
        .filter_map(|e| match &e.payload {
            sim_core::Payload::Trade {
                buyer, item, price, ..
            } if d.items[*item].garment.is_some() => Some((e.id, e.time, *buyer, *item, *price)),
            _ => None,
        })
        .take(4)
        .collect();
    if on_rail.is_empty() && sales.is_empty() {
        return;
    }
    ui.strong(format!("Coat rail · {} on the rail", on_rail.len()));
    for thing in on_rail {
        let item = &d.items[thing.item.unwrap()];
        let g = item.garment.as_ref().unwrap();
        object_history_link(
            ui,
            v,
            feed,
            watch,
            thing.serial,
            format!(
                "{} · {} {} {} · {} · {}",
                item.name,
                g.colour,
                g.fabric,
                g.shelter,
                item.price.max(1),
                garment_sizing(g)
            ),
        );
    }
    for (event, time, buyer, item, price) in sales {
        ui.horizontal_wrapped(|ui| {
            ui.weak(format!(
                "Sold {} · {price} ·",
                crate::chronicle::clock(time)
            ));
            if ui.link(&d.people[buyer].name).clicked() {
                select(v, feed, buyer);
            }
            ui.weak(format!("took the {}", d.items[item].name));
            if ui.link("See sale").clicked() {
                v.history = true;
                v.visit_event(event);
            }
        });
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

/// Pins or unpins the inspected subject without opening News.
fn watch_toggle(ui: &mut egui::Ui, watch: &mut observer::Watch, pin: finder::Target) {
    let (list, id) = match pin {
        finder::Target::Resident(i) => (&mut watch.marks, i),
        finder::Target::Place(j) => (&mut watch.rooms, j),
    };
    let on = list.contains(&id);
    if ui
        .small_button(if on { "Unpin" } else { "Pin to watchlist" })
        .clicked()
    {
        if on {
            list.retain(|&m| m != id)
        } else {
            list.push(id)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum ResidentPage {
    Now,
    Life,
    Details,
}

fn inspect(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    let ctx = ui.ctx().clone();
    let d = &feed.data;
    let f = &feed.view;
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
                    if ui.button("Stop following").clicked() {
                        v.release_follow();
                    }
                } else if ui.button("Follow").clicked() {
                    finder::apply(v, feed, watch, subject.0, finder::Action::Follow);
                }
                if ui.button("Locate").clicked() {
                    finder::apply(v, feed, watch, subject.0, finder::Action::Locate);
                }
                watch_toggle(ui, watch, subject.0);
                if let Some((s, _)) = feed.fleet.passenger(i) && ui.button("Inspect ferry").clicked() {
                    follow_ferry(v, feed, s);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut page, ResidentPage::Now, "Now");
                ui.selectable_value(&mut page, ResidentPage::Life, "Life");
                ui.selectable_value(&mut page, ResidentPage::Details, "Details");
            });
            ui.data_mut(|data| data.insert_temp(key, (i, page)));
        } else {
            page = ResidentPage::Life;
        }
        ui.separator();
    }
    egui::ScrollArea::vertical().id_salt((subject, page)).show(ui,|ui|{
if let Some(s) = inspected_sailing.and_then(|id| feed.fleet.live.get(&id)) { inspect_ferry(ui,v,feed,s); return; }
if v.peek.is_some() && v.embodiment.is_none() { ui.weak("Inspecting without moving the camera"); }
let room = match v.peek {
    Some(finder::Target::Place(id)) => Some(id),
    Some(finder::Target::Resident(_)) => None,
    None => v.room,
};
if let Some(j)=room{
let r=&d.rooms[j];ui.heading(&r.name);
watch_toggle(ui, watch, finder::Target::Place(j));
if r.key == sim_core::power::SITE {
    crate::spirit::entry(ui, v, feed, watch, crate::spirit::Subject::Generator);
    if v.embodiment.as_ref().is_some_and(|active| active.subject == crate::spirit::Subject::Generator) {
        crate::spirit::generator(ui, v, feed, watch);
        feeder_record(ui, v, feed, watch, j);
        return;
    }
}
if r.key == crate::furniture::SMOKEHOUSE {
    use crate::furniture::{SMOKE_LOADED, SMOKE_SHELVED, SMOKE_UNLOAD};
    if let Some((worker, progress)) = f.poses.iter().enumerate().find_map(|(i, pose)| {
        (pose.room == j).then_some(pose.smokehouse_progress).flatten().map(|p| (i, p))
    }) {
        let bay = if progress < SMOKE_LOADED {
            "Intake and salting"
        } else if progress < SMOKE_UNLOAD {
            "Smoking cabinet"
        } else if progress < SMOKE_SHELVED {
            "Unloading the cabinet"
        } else {
            "Finished stock and dispatch"
        };
        ui.label(format!("{bay} · {}", d.people[worker].name));
    } else {
        ui.label("No batch in progress");
    }
}

if let Some((hall, annexes)) = room_cutaway::divided_home(d, j) {
    let resident = &d.people[v.selected];
    let entry = if d.can_enter(v.selected, hall) { "can enter" } else { "cannot enter" };
    ui.label(format!("Household doors · {} {entry}", resident.name));
    ui.horizontal_wrapped(|ui| {
        for room in std::iter::once(hall).chain(annexes) {
            let name = if room == hall { "Hall" } else { d.inner_room_name(room) };
            if ui.add_enabled(room != j, egui::Button::new(name)).clicked() {
                open_room(v, feed, room, Some(45.));
            }
        }
    });
    if let Some(event) = f.events.iter().find(|event| {
        matches!(&event.payload, sim_core::Payload::Access {
            blocked: sim_core::Blocked::NoEntry { room }, ..
        } if d.household_room(*room) == hall)
    }) && let sim_core::Payload::Access { to, blocked, .. } = &event.payload {
        ui.label(format!("{} · {} · {}", crate::chronicle::clock(event.time), d.people[event.actor].name, blocked.describe(d, *to)));
    }
}

if let Some(heat) = f.room_heat[j] {
    let direction = match heat.celsius.cmp(&heat.target) {
        std::cmp::Ordering::Less => " · warming",
        std::cmp::Ordering::Greater => " · cooling",
        std::cmp::Ordering::Equal => "",
    };
    ui.label(format!("{}°C here{direction} · {}°C outside", heat.celsius, f.weather.celsius));
    if let Some((cook, near)) = heat.stove {
        ui.label(format!("{near}°C by the stove while {} cooks.", d.people[cook].name));
    } else if heat.off_grid_stove {
        ui.label("Wood stove · idle");
    }
}
place_service(ui, feed, j);
place_kitchen(ui, feed, j);
if r.key == sim_core::power::SITE {
    let grams = f.reach_power.road_fuel_grams();
    ui.label(if grams == 0 {
        "Road fuel · Awaiting the next morning delivery".into()
    } else {
        format!("Road fuel · {:.2} kg of petrol on hand", grams as f64 / 1_000.)
    });
    // The one shared dispenser: who is at it now, and the latest fill it gave.
    for ride in &f.road_rides {
        if let Some(i) = ride.rider
            && ride.refueling
            && let Some((sim_core::RidePhase::Fueling, _)) = crate::road_rides::rider_phase(feed, i)
        {
            let custody = if ride.owner == Some(i) { "their" } else { "the shared" };
            ui.colored_label(GOLD, format!(
                "At the pump · {} cranking petrol into {custody} {} · {:.2} of {:.2} kg in the tank",
                d.people[i].name,
                ride.kind.name(),
                ride.fuel_grams as f64 / 1_000.,
                ride.fuel_capacity() as f64 / 1_000.,
            ));
        }
    }
    if let Some((ride, fill)) = f
        .road_rides
        .iter()
        .filter_map(|ride| Some((ride, ride.last_fill?)))
        .max_by_key(|(_, fill)| fill.at)
    {
        ui.label(format!(
            "Last top-up · {} · {} · {:.2} kg into the {}",
            crate::chronicle::clock(fill.at),
            d.people[fill.rider].name,
            fill.grams as f64 / 1_000.,
            ride.kind.name(),
        ));
    }
}
for ride in f.road_rides.iter().filter(|ride| ride.parked == j && ride.rider.is_none()) {
    let owner = ride.owner.map_or("Shared", |owner| d.people[owner].name.as_str());
    ui.label(format!("{} · {owner} · {:.2} kg of petrol", ride.kind.name(), ride.fuel_grams as f64 / 1_000.));
}
weather_station(ui, feed, j);
ferry_service(ui, feed, j);
if let Some(stock) = &f.cold_stores[j] {
    let cafe = r.key == sim_core::power::CAFE;
    let (supply, cold) = f.reach_power.cold_store(cafe);
    let temperature = if cold { "cold" } else { "warm" };
    let name = if cafe { "Cold store" } else { "Fridge" };
    if ui.link(format!("{name} · {temperature} · {supply}")).on_hover_text("Inspect cooling and contents").clicked() {
        navigation::change_camera(v, |v| v.fridge = Some(j));
    }
    for line in &stock.stock {
        ui.label(line);
    }
}
if r.key == sim_core::power::WORKSHOP && f.reach_power.cold_store(false).0 == "unpowered" {
    ui.collapsing("Affected fridges", |ui| {
        for room in map_labels::affected_fridges(feed, d.district(j)) {
            if ui.link(&d.rooms[room].name).clicked() {
                open_room(v, feed, room, Some(52.));
            }
        }
        if !f.reach_power.room_powered(sim_core::power::CAFE)
            && let Some(cafe) = d.rooms.iter().position(|room| room.key == sim_core::power::CAFE)
            && ui.link("Café cold store").clicked()
        {
            open_room(v, feed, cafe, Some(52.));
        }
    });
}
// The sim's own reading of each appliance: the same feeder state that lights
// the windows and keeps the fridge cold, never a separate Preview flag.
if let Some(home) = f.home_appliances.get(d.household_room(j)).and_then(Option::as_ref) {
    let load: u32 = home.iter().map(|r| r.watts).sum();
    ui.label(format!(
        "Home supply · {} · drawing {load} W",
        f.reach_power.home_service().label()
    ));
    for r in home {
        if d.household_room(j) != j && matches!(r.appliance, sim_core::power::Appliance::Heater | sim_core::power::Appliance::Stove) {
            continue;
        }
        let line = format!("{} · {} · {}", r.appliance.label(), r.running.label(), r.why);
        match r.running {
            sim_core::power::Running::Disconnected | sim_core::power::Running::LoadShed => {
                ui.colored_label(GOLD, line);
            }
            sim_core::power::Running::Operating => {
                ui.colored_label(MINT, line);
            }
            sim_core::power::Running::Idle => {
                ui.label(line);
            }
        }
    }
}
let repair = crate::power::repair(f);
if let Some(state) = crate::power::room_state(feed, j, repair.is_some()) {
    let status = crate::power::room_label(feed, j, state);
    ui.colored_label(
        if state.interrupted() { GOLD } else { MINT },
        format!("{} · {status}", sim_core::power::NAME),
    );
    if state == crate::power::ServiceState::Recovering
        && let Some((worker, activity)) = repair
    {
        ui.label(format!("{} · {activity}", d.people[worker].name));
    }
} else if r.key == sim_core::power::SITE
    && let Some((worker, activity)) = repair
{
    ui.label(format!("{} · {activity}", d.people[worker].name));
}
observations::power(ui, feed, j);
feeder_record(ui, v, feed, watch, j);
if ui.link("Place history").clicked() {
    crate::navigation::go(
        v, feed, watch,
        crate::navigation::Destination::Chronicle(crate::chronicle::Page::Place(j)),
        crate::navigation::Source::Scene,
    );
}
place_account(ui, feed, j, v.selected);
observer::island_life::inspector(ui, watch, feed, v, finder::Target::Place(j));
if let Some(order) = f.cart_freight.as_ref().filter(|c|
    [c.supplier, c.depot, c.workshop, c.bench].contains(&j)) {
    cart_order_link(ui, v, f, order);
}
if f.cart_freight.is_none() && r.key == "reach-repair-room" && let Some(shortage) = f.cart_shortage {
    ui.colored_label(GOLD, shortage);
}
if matches!(r.key.as_str(), "reach-workshop" | "reach-repair-room" | "reach-prep-room")
    && let Some(method) = f.events.iter().find(|event| event.system == "cart-method") {
    ui.label(&method.detail);
}
if let Some(clinic) = f.clinic.as_ref().filter(|clinic| clinic.room == j) {
    match clinic.available {
        Ok(()) => ui.colored_label(MINT, "Open for drop-ins"),
        Err(reason) => ui.colored_label(GOLD, format!("No new visits · {reason}")),
    };
    ui.label("Morning shift · 08:00–12:00");
    if clinic.staffed {
        ui.label(format!("{} is on duty", d.people[clinic.nurse].name));
    }
    ui.label(format!(
        "{} of {} waiting places in use · {} fresh linens",
        clinic.waiting.len(), sim_core::CLINIC_WAITING_PLACES, clinic.linens,
    ));
    if let Some(latest) = &clinic.latest {
        ui.label(latest);
    }
}
if let Some(counter) = f.salt_counter.filter(|counter| counter.room == j) {
    let ink = if counter.bags == 0 { GOLD } else { MINT };
    ui.colored_label(ink, salt_status(d, f, counter));
    if let Some(miss) = &f.missed_freight {
        if miss.delivery.is_none() {
            ui.label(format!("{} {}", d.people[miss.delay.actor].name, miss.delay.detail));
        }
        if ui.link(format!("Inspect missed salt load #{}", miss.order)).clicked() {
            v.history = true;
            v.visit_event(miss.delay.id);
        }
        if let Some(shift) = &miss.shift {
            if ui.link(format!("{} {}", d.people[shift.actor].name, shift.detail)).clicked() {
                v.history = true;
                v.visit_event(shift.id);
            }
        }
        for event in [&miss.pickup, &miss.delivery, &miss.serving].into_iter().flatten() {
            if ui.link(format!("{} · {}", d.people[event.actor].name, event.detail)).clicked() {
                v.history = true;
                v.visit_event(event.id);
            }
        }
    }
}
for (_, line, _) in f.stripped.iter().filter(|(room, ..)| *room == j) {
    ui.colored_label(GOLD, line);
}
for (_, line, _) in f.storm_mended.iter().filter(|(room, ..)| *room == j) {
    ui.colored_label(MINT, line);
}
if let Some((_, lines)) = f.care.as_ref().filter(|(room, _)| *room == j) {
    for (fault, line) in lines {
        ui.colored_label(if *fault { GOLD } else { MINT }, line);
    }
}
if matches!(r.key.as_str(), "kitt-boatshed" | "bay-needle-cove-shed") {
    if r.key == "kitt-boatshed" {
        ui.strong("Roller bay");
        ui.label("Cradle empty");
    }
    ui.strong("Net frame");
    if let Some(worker) = f.poses.iter().position(|pose| {
        pose.room == j && pose.bench == Some(crate::workbenches::Trade::ShedNet)
    }) {
        ui.label(format!("{} is mending a net", d.people[worker].name));
    } else {
        ui.label("Frame idle");
    }
}
if let Some(bench) = f.workbenches.iter().find(|bench| bench.room == j) {
    let (title, status) = crate::workbenches::caption(d, bench);
    ui.strong(title);
    ui.colored_label(if status.starts_with("Frame stopped") || status.starts_with("Stand stopped") {
        GOLD
    } else {
        C::WHITE
    }, status);
}
for line in services::room_lines(d, f, j) {
    ui.label(line);
}
for note in services::notes_for(f, None).filter(|n| n.destination == j).take(3) {
    ui.colored_label(GOLD, &note.detail);
}
for route in f.freight_routes.iter().filter(|route| route.shop == j && !f.cart_freight.as_ref().is_some_and(|c| c.workshop == j)) {
    let line = freight::route_status(d, f, route);
    ui.colored_label(if route.waiting() { GOLD } else { MINT }, line);
}
let trail = d.settlements.iter().any(|town| town.trail.as_ref() == Some(&r.key));
if ui.button(if trail { "Frame trail stop" } else { "Frame room" }).clicked() {
    finder::apply(v, feed, watch, finder::Target::Place(j), finder::Action::Locate);
}
if trail {
    let approach = &d.rooms[r.parent];
    let distance = d.leg(r.parent, j).points().windows(2)
        .map(|pts| world(pts[0]).distance(world(pts[1])))
        .sum::<f32>();
    ui.label(format!("Sheltered bench · {distance:.0} m from {}", approach.name));
    if ui.link(format!("Go to {}", approach.name)).clicked() {
        open_room(v, feed, r.parent, Some(52.));
    }
    for (i, patch) in d.resources.iter().enumerate().filter(|(_, patch)| patch.work == j) {
        if let Some(stock) = f.resources.get(i) {
            ui.label(format!("{}: {} kg available", patch.name, stock.source));
        }
    }
}
if let Some(owner) = d.specialty_proprietor(j)
    && let Some((_, open)) = f.specialty_shops.iter().find(|&&(room, _)| room == j)
{
    ui.label(format!("Run by {}", d.people[owner].name));
    ui.strong(if *open { "Open" } else { "Closed" });
    match r.key.as_str() {
        "bay-bakery" => {
            if let Some((counter, service)) = d.objects.iter().enumerate().find(|(_, o)| o.room == j) {
                ui.label(format!("{} portions ready", f.stock[counter]));
                for &item in &service.resolved_meals {
                    ui.label(&d.items[item].name);
                }
            }
        }
        "bay-market" => {
            ui.label("Self-service till · 7 am to 7 pm");
        }
        "bay-forge" => {
            ui.label("Sharpens worn kelp knives while the forge is staffed.");
            if let Some(resource) = d.resources.iter().position(|r| r.key == "reclaimed-steel") {
                let available = f.resources[resource].stored.saturating_sub(d.resources[resource].daily_use);
                ui.label(format!("{available} kg of steel available for repairs"));
            }
        }
        _ => {}
    }
}
if let Some((room, count, status)) = f.meadow_hunt
    && room == j
{
    ui.label(format!("{count} meadow hares · {status}"));
}
for &(site, visibility) in &f.wildlife {
    if site.room == j {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{} · {}", site.fauna.display_name(), visibility.caption()));
            if ui.link("View habitat").clicked() {
                focus(v, crate::wildlife::center(site), 32.);
            }
        });
    }
}
let moments = live_room_moments(d, f, j);
let n = moments.iter().map(|(_, _, peer)| 1 + usize::from(peer.is_some())).sum::<usize>();
ui.strong("Here now");
if moments.is_empty() {
    ui.weak("Nobody is settled here right now.");
}
for (i, verb, peer) in moments {
    ui.horizontal_wrapped(|ui| {
        if ui.link(&d.people[i].name).clicked() { select(v, feed, i); }
        if let Some(other) = peer {
            ui.label("and");
            if ui.link(&d.people[other].name).clicked() { select(v, feed, other); }
        }
        let pose = &f.poses[i];
        if let Some(role) = pose.clinic {
            ui.label(role.caption());
        } else if let Some(duty) = pose.duty.and_then(|duty| d.duties.get(duty)) {
            ui.label("is working:");
            ui.label(&duty.name);
        } else if let Some(exercise) = pose.exercise {
            ui.label(exercise.caption());
        } else if pose.act == Act::Personal
            && let Some(hobby) = pose.hobby.and_then(|hobby| d.hobby_list.get(hobby))
        {
            ui.label("is at leisure:");
            ui.label(&hobby.name);
        } else {
            ui.label(verb);
        }
    });
}
ui.separator();
ui.label(format!("{}\n{} C\n{}: {}\nOccupants {n}/{}",r.building,f.temp[j],d.people[v.selected].name,if d.can_enter(v.selected,j){"admitted"}else{"no access"},r.capacity));
ui.collapsing("Diagnostics",|ui|{ui.label(format!("#{}   {:?}\n{} x {} m   elevation {} m\n{:?} access   inbound {}",j,r.portal,r.width,r.depth,r.z,r.rule(),f.reserved[j]));for (i, pose) in f.poses.iter().enumerate().filter(|(_, pose)| pose.room == j) {
    if let Some(slot) = pose.seat {
        ui.label(format!("{}: seat {}", d.people[i].name, slot + 1));
    }
}
});
let moored: Vec<_> = f.vessels.iter().filter(|boat| boat.place == sim_core::Place::Room(j) && boat.user.is_none()).collect();
if !moored.is_empty() {
    ui.strong("Moored vessels");
    for boat in moored {
        object_history_link(ui, v, feed, watch, boat.serial, format!("{} · {}", boat.name, vessel_condition(d, boat)));
    }
}
coat_rail(ui, v, watch, feed, j);
let objects = f.storied_objects.iter().filter(|thing| match thing.place {
    sim_core::Place::Room(room) => room == j,
    sim_core::Place::Stored(container) => d.containers.get(container).is_some_and(|c| c.room == Some(j)),
    sim_core::Place::Carried(_) | sim_core::Place::Worn(_) => false,
});
let mut objects = objects.peekable();
if objects.peek().is_some() {
    ui.collapsing("Individual objects", |ui| {
        for thing in objects {
            let label = match thing.place {
                sim_core::Place::Stored(container) => format!("{} #{} · {}", thing.name, thing.serial, d.containers[container].name),
                _ => format!("{} #{}", thing.name, thing.serial),
            };
            object_history_link(ui, v, feed, watch, thing.serial, label);
        }
    });
}
for (k,o) in d.objects.iter().enumerate().filter(|(_,o)|o.room==j){ui.label(format!("{} / eat {} min\n{} of {} seats in use   {} meals",o.name,o.minutes,f.seats[k],o.slots,f.stock[k]));}
for p in d.active_residents().filter(|p| p.home == j) {
    if p.is_tourist() {
        ui.weak(format!("Inn guest: {}, visiting from the mainland", p.name));
    } else {
        ui.weak(format!("Home of {}", p.name));
        // A host's door leads to the neighbours they have fed.
        let guests = f.welcomes.iter().filter(|w| w.host == p.id && !w.supper_note.is_empty()).count();
        if guests > 0 && ui.link(format!("Who {} has had to supper", p.name)).clicked() {
            select(v, feed, p.id);
        }
    }
}
return}
let i = v.peek.and_then(finder::Target::resident).unwrap_or(v.selected);
let p = &d.people[i];
if page == ResidentPage::Now {
    ui.colored_label(MINT, format!("{} {}", p.name, observer::news::doing(d, f, i)));
    if f.focus.0 != i {
        ui.spinner();
        return;
    }
    let a = &f.focus.1;
    if let Some(reason) = why::decision_reason(d, i, a).or_else(|| why::caption(d, i, a)) {
        ui.label(reason);
    }
    if a.end > a.start && a.end > f.minute {
        let remaining = a.end - f.minute;
        ui.add(egui::ProgressBar::new(
            ((f.visual_time() - a.start as f64) / (a.end - a.start) as f64).clamp(0., 1.) as f32
        ).text(format!("{remaining} min left")));
    }
    join::resident(ui, v, feed, watch, i);
    ui.separator();
    whisper_section(ui, v, feed, i);
    if f.poses[i].angling.is_none() && (f.fishing.bar.is_none() || f.fishing.urged) {
        crate::rod::section(ui, feed, i, v, watch);
    }
    return;
}
if page == ResidentPage::Life {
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
        ui.label(if p.is_tourist() { "Visitor · gone home to the mainland" } else { "Inactive resident" });
        return;
    }
    observations::resident(ui, feed, i);
    plate_section(ui, v, feed, i);
    kitchen_circle(ui, v, feed, watch, i);
    trend_section(ui, v, feed, watch, i);
    return;
}
if ui.link(format!("Visit {}", d.rooms[f.poses[i].room].name)).clicked() {
    crate::navigation::go(v, feed, watch, crate::navigation::Destination::Room(f.poses[i].room, 72.), crate::navigation::Source::Scene);
}
if let Some(line) = f.tourists.get(&i) {
    ui.colored_label(GOLD, line);
}
observer::island_life::inspector(ui, watch, feed, v, finder::Target::Resident(i));
if let Some(outing) = crate::wildlife::outing(d, f, i) {
    ui.label(outing);
    if f.poses[i].hunt.is_some()
        && let Some((room, count, status)) = f.meadow_hunt
    {
        ui.label(format!("{count} meadow hares · {status}"));
        if ui.link("Open Upper Meadow").clicked() {
            open_room(v, feed, room, Some(38.));
        }
    }
    if let Some(room) = f.poses[i].wildwatch
        && ui.link("Open wildlife lookout").clicked()
    {
        open_room(v, feed, room, Some(38.));
    }
}

if f.focus.0 != i {
    ui.spinner();
    return;
}
if let Some(history) = winter_trade_history(d, f, i) {
    ui.label(history);
}
if f.focus_gutter_waiting_for_thaw {
    ui.label("The gutter is still blocked. Deep snow makes it unsafe to set up the ladder.");
}
let a = &f.focus.1;
if p.machine.is_some() && let Some(feeder) = sim_core::icon_power::feeder(&d.rooms[p.home].key) {
    use sim_core::icon_power::{CAPACITY, RESERVE, draw};
    let battery = a.icon_battery;
    ui.label(format!("Charge {} / {} · return reserve {} units", battery.charge, CAPACITY, battery.charge.min(RESERVE)));
    ui.label(format!("Battery draw {} units/min", draw(a.act, battery.returning).min(battery.charge)));
    let dock = &d.rooms[p.home].name;
    let supply = if f.reach_power.dock_powered(feeder) { "powered" } else { "unpowered" };
    ui.label(format!("{dock} charger · {supply}"));
    if let Some(status) = f.poses[i].icon_charge_caption {
        ui.colored_label(MINT, status);
    }
}
let pos = location(feed, i);
let left = a.end.saturating_sub(f.minute);
let failure = if a.act == Act::Wait {
    f.events.iter().find(|event| {
        event.actor == i && event.time == a.start && matches!(event.payload, sim_core::Payload::Failure | sim_core::Payload::Access { .. })
    })
} else {
    None
};
let supply = supply_caption(d, f, &feed.fleet, i);
let voyage_caption = || f.poses[i].voyage.map(|voyage| f.voyage_caption(d, &voyage));
let pose = &f.poses[i];
for ride in f.road_rides.iter().filter(|ride| ride.owner == Some(i)) {
    if ride.rider.is_none() {
        ui.label(format!("{} parked at {} · {:.2} kg of petrol", ride.kind.name(), d.rooms[ride.parked].name, ride.fuel_grams as f64 / 1_000.));
        if ui.link("Show parking place").clicked() {
            open_room(v, feed, ride.parked, Some(38.));
        }
    }
    if let Some(fill) = ride.last_fill {
        ui.label(format!("{} added {:.2} kg at Relay Yard on day {}", d.people[fill.rider].name, fill.grams as f64 / 1_000., fill.at / 1440 + 1));
    }
}
let activity = if let Some((load, leg)) = &supply {
    ui.colored_label(GOLD, load);
    format!("{leg} · {left} min left")
} else if let Some(ride) = f.road_rides.iter().find(|ride| ride.rider == Some(i)) {
    let custody = if ride.owner == Some(i) { "their" } else { "the shared" };
    if ride.refueling && left <= sim_core::REFUEL_MINUTES {
        format!("Refueling {custody} {} at {} · {left} min left", ride.kind.name(), d.rooms[a.target].name)
    } else {
        format!("Taking {custody} {} to {} · {:.2} kg of petrol", ride.kind.name(), d.rooms[a.target].name, ride.fuel_grams as f64 / 1_000.)
    }
} else if let Some(task) = f.gangway_activity(i) {
    format!("Is {task} · {left} min left")
} else if let Some(task) = f.reach_power.kitchen_activity(i) {
    format!("Is {task} · {left} min left")
} else if let Some(role) = f.poses[i].clinic {
    ui.colored_label(MINT, role.caption());
    why::progress_label(d, a, voyage_caption(), left)
} else if let Some(lesson) = f.poses[i].chisel_lesson {
    format!("{} · {left} min left", lesson.caption(d))
} else if let Some(duty) = pose.duty {
    format!("{} · {} · {left} min left", d.duties[duty].name, d.rooms[a.room].name)
} else {
    why::progress_label(d, a, voyage_caption(), left)
};
let tool = pose.tool_caption(d);
let activity = match activity.split_once(" · ") {
    Some((action, detail)) => format!("{action}{tool} · {detail}"),
    None => format!("{activity}{tool}"),
};
for note in services::notes_for(f, Some(i)).take(2) {
    ui.colored_label(
        GOLD,
        format!(
            "{} to the {} at {:02}:{:02} · {}",
            note.role.name(),
            d.rooms[note.destination].name,
            note.time % 1440 / 60,
            note.time % 60,
            note.detail
        ),
    );
}
if let Some((event, _, _)) = crate::activity::kindness(f, i)
    && ui.link(&event.detail).clicked()
{
    crate::navigation::go(v, feed, watch,
        crate::navigation::Destination::Chronicle(crate::chronicle::Page::Event(event.id)),
        crate::navigation::Source::Scene);
}
let show_trip = supply.is_none() && a.act == Act::Travel;
if show_trip {
    ui.strong(why::trip_destination(d, i, a));
    ui.label(activity);
    ui.weak(format!("Last stop · {}", d.rooms[a.room].name));
    if let Some(choice) = f.events.iter().find(|event| {
        event.actor == i && event.time == a.decided
            && matches!(&event.payload, sim_core::Payload::Decision(_))
    })
        && why::live_favor_choice(&f.poses[i], choice)
        && let Some(origin) = why::favor_origin(choice, |id| f.events.iter().find(|e| e.id == id))
        && let sim_core::Payload::Exchange { aid: Some(aid), .. } = &origin.payload
    {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("Looking for {}", d.people[aid.helper].name));
            if ui.link(why::favor_caption(d, origin, aid.helper)).clicked() {
                crate::navigation::go(v, feed, watch,
                    crate::navigation::Destination::Chronicle(crate::chronicle::Page::Event(origin.id)),
                    crate::navigation::Source::Scene);
            }
        });
    }
} else {
    ui.strong(activity);
    if supply.is_none() {
        let room = [f.bay_gangway_lift, f.bay_gangway_survey]
            .into_iter()
            .flatten()
            .find_map(|(worker, room)| (worker == i).then_some(room))
            .unwrap_or(a.room);
        let place = &d.rooms[room];
        ui.horizontal_wrapped(|ui| {
            ui.weak("At");
            if ui.link(&place.name).clicked() {
                open_room(v, feed, room, Some(52.));
            }
        });
    }
}
if !f.exercise_history.is_empty() {
    egui::CollapsingHeader::new("Recent exercise")
        .default_open(f.poses[i].exercise.is_some() || a.ridge_date.is_some())
        .show(ui, |ui| {
            for event in &f.exercise_history {
                ui.label(format!("{} · {}", calendar(event.time), event.detail));
            }
        });
}
if a.act == Act::Wait
    && let Some(event) = f.events.iter().find(|event| {
        event.actor == i && event.time == a.start
            && matches!(event.payload, sim_core::Payload::CrowdYield { .. })
    })
{
    ui.colored_label(GOLD, &event.detail);
}
if let Some(event) = failure {
    // The access answer's own reason when the walk was refused.
    let text = match &event.payload {
        sim_core::Payload::Access { to, blocked, .. } => blocked.describe(d, *to),
        _ => why::blocked_action(&event.detail).into(),
    };
    ui.colored_label(GOLD, text);
} else if let Some(peer) = f.poses[i].visit_peer {
    ui.colored_label(MINT, format!("Meeting {} at {}", d.people[peer].name, d.rooms[f.poses[i].dest].name));
} else if supply.is_none() && let Some(reason) = why::decision_reason(d, i, a) {
    ui.colored_label(MINT, reason);
} else if show_trip {
    ui.weak("No reason recorded for this trip.");
}
if a.act == Act::Travel && d.people[i].needs_step_free_path
    && let Some(&next) = f.poses[i].path.first()
{
    ui.horizontal_wrapped(|ui| {
        ui.weak("Next on the route");
        if ui.link(&d.rooms[next].name).clicked() {
            open_room(v, feed, next, Some(52.));
        }
    });
}
if let Some(order) = f.cart_freight.as_ref().filter(|c| {
    c.fitter == i || f.freight.iter().any(|truck| truck.order == Some(c.order) && truck.driver == Some(i))
}) {
    cart_order_link(ui, v, f, order);
}
ui.add(egui::ProgressBar::new(
    ((f.visual_time() - a.start as f64) / (a.end - a.start).max(1) as f64).clamp(0., 1.) as f32
));
if let Some(dish) = d.favorite_dish(i, a) {
    let label = if a.learned_favorite == Some(dish) { "Learned favorite" } else { "Favorite dish" };
    ui.label(format!("{label} · {}", d.items[dish].name));
}
if let Some(sim_core::plate::BerryRyeRecipe::Known { origin, teacher }) = a.berry_rye_recipe {
    let recipe = match teacher {
        Some(teacher) if teacher != origin => format!(
            "Learned berry rye porridge from {}. {} first made it with berry preserve in place of smoked fish.",
            d.people[teacher].name, d.people[origin].name
        ),
        Some(_) => format!("Learned berry rye porridge from its inventor, {}.", d.people[origin].name),
        None => "Invented berry rye porridge by using berry preserve in place of smoked fish.".into(),
    };
    ui.label(recipe);
}
if let Some(meal) = why::active_meal_caption(d, i, a) {
    ui.colored_label(MINT, meal);
}
ui.collapsing("Diagnostics",|ui|{
    if ui.small_button("Copy CLI follow").clicked() {
        ctx.copy_text(follow_command(feed.seed, f.minute, &p.name));
    }
    if let Some(slot)=d.bed(i){ui.label(format!("Home bed {}",slot+1));}
    if let Some(slot)=a.seat{ui.label(format!("Table {} / seat {}",slot/6+1,slot%6+1));}
    ui.label(format!("#{} · {} years\n{} / home {}", i, p.age, p.role, d.rooms[p.home].name));
    if let Some(m) = &p.machine { ui.label(&m.platform); }
    ui.label(format!("Task: {}", p.task));
    ui.label(format!("Place: {}", f.place));
    ui.label(format!("Room {} · leg target {} · plan {:?}", a.room, a.target, a.plan));
    if let Some(event) = failure { ui.label(&event.detail); }
    if let Some((chose, score)) = why::account(d, i, a).first() {
        ui.weak(format!("Decided {} ({} min ago)", time_of_day(a.decided), f.minute.saturating_sub(a.decided)));
        ui.label(format!("Chose to {chose} ({score})"));
        if let Some(top) = a.weighed.first() && let Some(need) = why::pressure(a, top.act) { ui.weak(format!("now: {need}")); }
        if let Some(note) = why::changed(d, i, a) { ui.colored_label(GOLD, note); }
        for line in why::runner_up_lines(d, i, a) { ui.label(line); }
    }
    if let Some(w) = &f.why { ui.label(w); }
    for (&counter, &until) in &a.retry_meal {
        if until > f.minute && let Some(service) = d.objects.get(counter) {
            ui.label(format!("{} was unavailable. Recheck in {} min.", d.rooms[service.room].name, until - f.minute));
        }
    }
    ui.label(format!("[{:.1}, {:.1}, {:.1}] m (display)",pos.x,pos.z,pos.y));
    ui.label(format!("Hunger {}   Fatigue {}   Strain {}\nThermal gap {}   Emotion {}   Mood {}\nSocial {}   Duty {}   Community {}",a.hunger,a.fatigue,a.strain,a.cold,a.emotion,a.mood,p.social,p.duty,p.community));
    ui.label(format!("Act {:?}",a.act));
    ui.label("Raw scores");ui.label(&a.scores);
    ui.label("Beliefs");ui.label(format!("{:?}",a.belief));
});
if crate::activity::grip_pose(d, &f.poses[i], false).is_some()
    && let Some(piece) = f
        .workshop_drills
        .iter()
        .chain(&f.cart_workpieces)
        .find(|piece| Some(piece.serial) == f.poses[i].hand_object)
{
    ui.label(format!("Holding the {}", piece.name));
}
if let Some((action, j)) = social_partner(f, i) {
    ui.horizontal_wrapped(|ui| {
        let evening = a.act == Act::Talk
            && a.bonds.get(&j).and_then(|b| b.romance)
                .is_some_and(|r| r.evening == Some(a.start));
        ui.label(if evening { "Spending the evening with" } else { action });
        let (topic, source) = conversation_topic(f, i, j);
        if let Some(source) = source
            && ui.link(topic.label()).clicked()
        {
            v.history = true;
            v.visit_event(source);
        }
        if ui.link(&d.people[j].name).clicked() {
            select(v, feed, j);
        }
    });
}
if let Some(event) = f.events.iter().find(|e| {
    e.system == "romance" && (e.actor == i || e.peer == Some(i))
}) {
    ui.label(&event.detail);
}
if let Some((verb, item, direction, peer, event)) = last_exchange(f, i)
    && let (Some(item), Some(person)) = (d.items.get(item), d.people.get(peer))
{
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("{verb} {} {direction}", item.name));
        if ui.link(&person.name).clicked() {
            select(v, feed, peer);
        }
        if ui.link("See exchange").clicked() {
            v.history = true;
            v.visit_event(event);
        }
    });
}
if let Some((hobby, source, visits, root)) = hobby_trial(d, a) {
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("Trying {hobby}, suggested by"));
        if ui.link(&d.people[source].name).clicked() {
            select(v, feed, source);
        }
        ui.weak(match visits {
            0 => "Not practised yet".to_string(),
            1 => "Practised on 1 day".to_string(),
            _ => format!("Practised on {visits} days"),
        });
        if f.events.iter().any(|e| e.id == root) && ui.link("See conversation").clicked() {
            v.history = true;
            v.visit_event(root);
        }
    });
}
for thing in f.storied_objects.iter().filter(|thing| {
    thing.place.holder(d) == Some(i) || (thing.owner == sim_core::Owner::Person(i)
        && (thing.item.is_some_and(|item| d.items[item].category == "outerwear")
            || f.chronicle.accounts.objects.contains_key(&thing.serial)))
}) {
    let location = match thing.place {
        sim_core::Place::Worn(_) => "wearing it",
        sim_core::Place::Room(room) => d.rooms[room].name.as_str(),
        sim_core::Place::Stored(container) => d.containers[container].name.as_str(),
        _ => "on their person",
    };
    // A coat's look and whether it fits this resident's frame, from the same
    // rule the wardrobe uses to choose it.
    let fit = thing.item.and_then(|item| d.items[item].garment.as_ref()).map_or(String::new(), |garment| {
        let person = &d.people[i];
        match sim_core::misfit(person, &d.bodies[person.body], garment) {
            Some(why) => format!(" · does not fit: {why}"),
            None => format!(" · {} {} {}, fits", garment.colour, garment.fabric, garment.brand),
        }
    });
    // Its condition, from the same wear rules that decide mending and buying.
    let state = thing.item.filter(|&item| d.items[item].garment.is_some()).map_or("", |item| {
        let uses = d.items[item].uses;
        if sim_core::garment_past_mending(thing.left, uses, thing.garment_mended) {
            " · worn past mending, wants replacing"
        } else if sim_core::garment_worn(thing.left, uses) {
            " · worn thin"
        } else if thing.garment_mended {
            " · patched"
        } else {
            ""
        }
    });
    object_history_link(ui, v, feed, watch, thing.serial, format!("{} #{} · {location}{fit}{state}", thing.name, thing.serial));
}
if let Some((voyage, boat)) = f.poses[i].voyage.and_then(|v| Some((v, f.vessels.iter().find(|boat| boat.serial == v.boat)?))) {
    object_history_link(ui, v, feed, watch, boat.serial, format!("{} · {}", f.voyage_caption(d, &voyage), vessel_condition(d, boat)));
    let mooring = voyage.harbor;
    if ui.link(format!("Go to {}", d.rooms[mooring].name)).clicked() {
        open_room(v, feed, mooring, Some(64.));
    }
}
ui.separator();
if let Some(storm)=&f.storm{ui.colored_label(GOLD,format!("Storm: {storm}"));}
ui.collapsing("Needs", |ui| {
    for (name, value) in f.needs {
        ui.add(egui::ProgressBar::new(value as f32 / 100.).text(format!("{name} {value}")));
    }
});
if !f.feuds.is_empty(){ui.colored_label(GOLD,format!("Feuding with {}",f.feuds.iter().filter_map(|&k|d.people.get(k)).map(|q|q.name.as_str()).collect::<Vec<_>>().join(", ")));}
if f.circle.len()>1{ui.label(format!("Circle of {}: {}",f.circle.len(),f.circle.iter().filter(|&&k|k!=i).take(6).filter_map(|&k|d.people.get(k)).map(|q|q.name.as_str()).collect::<Vec<_>>().join(", ")));}
{
    // The island's history lives in the Chronicle window; link to this resident's part of it.
    let moments = f.chronicle.of_person(i).len();
    let label = match moments {
        0 => format!("Chronicle: nothing about {} yet", p.name),
        1 => format!("Chronicle: 1 moment with {}", p.name),
        n => format!("Chronicle: {n} moments with {}", p.name),
    };
    if ui.link(label).on_hover_text("Open the island chronicle at this resident").clicked() {
        watch.chronicle.open_person(i);
    }
    if ui.link("Search their history").clicked() {
        watch.chronicle.open_search(&p.name);
    }
    // Their own days, stretch by stretch, and the longer stories they are in.
    if ui
        .link(format!("{}'s days, told", p.name))
        .on_hover_text("Where they went, what they chose and why, whom they met and what went wrong, day by day")
        .clicked()
    {
        watch.chronicle.open_life(i);
    }
    let stories = f.tales.of_person(i).len();
    if stories > 0
        && ui
            .link(format!("Stories: {stories} with {}", p.name))
            .on_hover_text("Gifts, favours, feuds and the rest, told whole from the record")
            .clicked()
    {
        watch.chronicle.open_page(crate::chronicle::Page::Stories(Some(i)));
    }
}
ui.collapsing("Memories",|ui|{for (id,note) in a.memories.iter().rev(){ui.label(format!("#{id} {note}"));}});
if ui.link("People · Relationships and news").clicked() {
    watch.chronicle.open_page(crate::chronicle::Page::Relationships(i));
}
ui.collapsing("Relationships", |ui| {
    for (&j, b) in &a.bonds {
        ui.horizontal_wrapped(|ui| {
            if ui.link(&d.people[j].name).clicked() {
                select(v, feed, j);
            }
            if let Some(romance) = b.romance {
                ui.label(if romance.mutual { "Mutual romantic interest" } else { "Chose to stay friends" });
            }
            ui.weak(format!("trust {:+} · met {}", b.trust, b.familiar));
            if ui.link("Shared history").clicked() {
                let (first, second) = crate::chronicle::social::pair(i, j);
                watch.chronicle.open_page(crate::chronicle::Page::Pair(first, second));
            }
        });
    }
});
ui.collapsing("Recent events", |ui| {
    let mut found = false;
    for e in f.events.iter().filter(|e| e.actor == i || e.peer == Some(i)).take(8) {
        found = true;
        let caption = e.detail.split('|').next().filter(|s| !s.trim().is_empty()).unwrap_or(&e.kind);
        if ui.link(format!("{} · {caption}", time_of_day(e.time))).clicked() {
            v.history = true;
            v.event_back.clear();
            v.event = Some(e.id);
        }
    }
    if !found {
        ui.weak("No recent events for this resident.");
    }
});
});
}

impl View {
    pub(crate) fn visit_event(&mut self, to: u64) {
        const MAX_BACK: usize = 64;
        if let Some(from) = self.event.filter(|&from| from != to) {
            if self.event_back.len() == MAX_BACK {
                self.event_back.remove(0);
            }
            self.event_back.push(from);
        }
        self.event = Some(to);
    }
}
fn event_link(ui: &mut egui::Ui, v: &mut View, to: u64) {
    if ui.link(format!("#{to}")).clicked() {
        v.visit_event(to);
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


fn event_residents(
    data: &sim_core::Content,
    event: &sim_core::Event,
) -> impl Iterator<Item = usize> {
    [
        Some(event.actor),
        event.peer.filter(|&peer| peer != event.actor),
    ]
    .into_iter()
    .flatten()
    .filter(|&id| data.people.get(id).is_some())
}

fn open_cart_order(v: &mut View, f: &bridge::Frame, order: &sim_core::CartFreight) {
    v.history = true;
    v.event = None;
    v.story_report = None;
    v.story_order = Some(order.order);
    v.story_events.clear();
    remember_supply_story(v, &f.events);
}

fn cart_order_link(
    ui: &mut egui::Ui,
    v: &mut View,
    f: &bridge::Frame,
    order: &sim_core::CartFreight,
) {
    if ui
        .link(format!("{} #{}", sim_core::COMMISSION_NAME, order.order))
        .clicked()
    {
        open_cart_order(v, f, order);
    }
    ui.label(&order.status);
}

fn cart_order_view(ui: &mut egui::Ui, v: &mut View, feed: &Feed, order: &sim_core::CartFreight) {
    ui.horizontal(|ui| {
        ui.strong(format!("{} #{}", sim_core::COMMISSION_NAME, order.order));
        if ui.button("Close order").clicked() {
            v.story_order = None;
        }
    });
    ui.label(&order.status);
    ui.horizontal_wrapped(|ui| {
        for (room, name) in [
            (order.supplier, "Cooperative"),
            (order.depot, "Harbor depot"),
            (order.workshop, "Workshop"),
            (order.bench, "Repair bench"),
        ] {
            if ui.link(name).clicked() {
                open_room(v, feed, room, Some(65.));
            }
        }
        if let Some(driver) = feed
            .view
            .freight
            .iter()
            .find(|t| t.order == Some(order.order))
            .and_then(|t| t.driver)
            && ui
                .link(format!("Follow {}", feed.data.people[driver].name))
                .clicked()
        {
            navigation::change_camera(v, |v| select_resident(v, feed, driver));
            v.follow = true;
            v.zoom = 45.;
        }
    });
    let mut events: Vec<_> = feed.view.events.iter().filter(|e| {
        matches!(e.payload, sim_core::Payload::Freight { order: id, .. }
            | sim_core::Payload::Supply { order: id, .. } if id == order.order || id == order.supplier_order)
    }).filter(|e| matches!(e.kind.as_str(), "ask" | "made" | "short" | "carry" | "deliver" | "shift"
        | "loading" | "drive" | "delayed" | "cancelled" | "join" | "in-use" | "unloaded" | "next-use")).collect();
    events.sort_by_key(|e| e.id);
    egui::ScrollArea::vertical()
        .id_salt("cart-order-steps")
        .max_height(125.)
        .show(ui, |ui| {
            for e in events {
                ui.horizontal_wrapped(|ui| {
                    ui.weak(time_of_day(e.time));
                    ui.label(format!("{} · {}", feed.data.people[e.actor].name, e.detail));
                    event_link(ui, v, e.id);
                });
            }
        });
}

fn remember_supply_story(v: &mut View, events: &[sim_core::Event]) {
    if let Some(report) = v.story_report {
        crate::harbor_story::remember(&mut v.story_events, events, report);
    }
    let Some(order) = v.story_order else { return };
    for event in events {
        if matches!(event.payload, sim_core::Payload::Supply { order: id, .. } if id == order)
            && !v.story_events.iter().any(|old| old.id == event.id)
        {
            v.story_events.push(event.clone());
        }
    }
    v.story_events.sort_by_key(|event| event.id);
}

/// Open the Log on one harbor account and keep its story from now on.
pub(crate) fn open_harbor_story(v: &mut View, f: &bridge::Frame, report: u64) {
    v.history = true;
    v.story_order = None;
    v.story_report = Some(report);
    v.story_events.clear();
    remember_supply_story(v, &f.events);
    v.visit_event(report);
}

/// The grounded-skiff story, step by step, from the fault the witness saw to
/// the listener's repair. Each step opens its own recorded event in the Log.
fn harbor_story_view(ui: &mut egui::Ui, v: &mut View, feed: &Feed, report: u64) {
    use crate::harbor_story::{Step, find, line};
    let d = &feed.data;
    ui.separator();
    ui.horizontal(|ui| {
        ui.strong("Harbor story");
        if ui.button("Close story").clicked() {
            v.story_report = None;
        }
    });
    let story = v.story_events.clone();
    for step in Step::ALL {
        let e = find(&story, report, step);
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("{:<7}", step.label()));
            let text = line(d, &story, report, step);
            match e {
                Some(_) => ui.label(text),
                None => ui.weak(text),
            };
            let Some(e) = e else { return };
            if ui
                .link(format!("Inspect #{}", e.id))
                .on_hover_text(format!(
                    "Open this {} in the Log: {}",
                    step.label().to_lowercase(),
                    event_time(e.time, feed.view.minute)
                ))
                .clicked()
            {
                v.visit_event(e.id);
            }
            if ui
                .link(format!("Follow {}", d.people[e.actor].name))
                .clicked()
            {
                navigation::change_camera(v, |v| select_resident(v, feed, e.actor));
                v.follow = true;
                v.zoom = 45.;
            }
            let place = match &e.payload {
                sim_core::Payload::Decision(plan) => plan.to,
                sim_core::Payload::HarborAccount { harbor, .. } => *harbor,
                _ => e.room,
            };
            if ui.link(format!("Go to {}", d.rooms[place].name)).clicked() {
                open_room(v, feed, place, Some(70.));
            }
        });
    }
}

fn events(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    let d = &feed.data;
    let f = &feed.view;
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!(
            "Log   {} events / {} decisions",
            f.total, f.decisions
        ));
        for (name, field) in [
            ("Person", &mut v.person),
            ("Place", &mut v.place),
            ("Type", &mut v.kind),
            ("Minute >=", &mut v.after),
        ] {
            ui.label(name);
            ui.add(egui::TextEdit::singleline(field).desired_width(88.));
        }
        if ui.button("Live").clicked() {
            v.event_back.clear();
            v.event = None
        }
    });
    if v.event.is_some()
        && ui
            .add_enabled(!v.event_back.is_empty(), egui::Button::new("Back"))
            .clicked()
    {
        v.event = v.event_back.pop();
    }
    if let Some(id) = v.event {
        // A followed story keeps its own events after the log rolls over.
        let kept = v.story_events.clone();
        if let Some(e) = f.events.iter().chain(&kept).find(|e| e.id == id) {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Go to room").clicked() {
                    open_room(v, feed, e.room, Some(70.));
                }
                for id in event_residents(d, e) {
                    if ui.button(format!("Follow {}", d.people[id].name)).clicked() {
                        navigation::change_camera(v, |v| select_resident(v, feed, id));
                        v.follow = true;
                        v.zoom = 45.;
                    }
                }
                if crate::chronicle::search::Record::new(&f.chronicle, &f.events)
                    .hit(id)
                    .is_some()
                    && ui
                        .link("Search their history")
                        .on_hover_text("Open this event’s causes and consequences in Chronicle")
                        .clicked()
                {
                    watch.chronicle.open_page(crate::chronicle::Page::Event(id));
                }
                ui.strong(format!(
                    "#{id}   {}   {}",
                    event_time(e.time, f.minute),
                    e.kind
                ))
                .on_hover_text(format!("Simulation minute {}", e.time));
            });
            ui.label(&e.detail);
            if let sim_core::Payload::Supply { order, .. }
            | sim_core::Payload::Freight { order, .. } = e.payload
            {
                if ui.button("Follow this supply story").clicked() {
                    if let Some(cart) = f
                        .cart_freight
                        .as_ref()
                        .filter(|c| order == c.order || order == c.supplier_order)
                    {
                        open_cart_order(v, f, cart);
                    } else {
                        v.story_order = Some(order);
                        v.story_events.clear();
                        remember_supply_story(v, &f.events);
                    }
                }
            }
            let known: Vec<_> = f.events.iter().chain(&kept).cloned().collect();
            if let Some(report) = crate::harbor_story::report_of(e, &known)
                && v.story_report != Some(report)
                && ui.button("Follow this harbor story").clicked()
            {
                open_harbor_story(v, f, report);
            }
            ui.horizontal_wrapped(|ui| {
                ui.label("Causes:");
                if e.parents.is_empty() {
                    ui.weak("none recorded");
                }
                for &p in &e.parents {
                    if known.iter().any(|row| row.id == p) {
                        event_link(ui, v, p);
                    } else {
                        ui.weak(format!("#{p} (older than this view)"));
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Effects in view:");
                let mut effects: Vec<u64> = known
                    .iter()
                    .filter(|row| row.parents.contains(&id))
                    .map(|row| row.id)
                    .collect();
                effects.sort_unstable();
                effects.dedup();
                if effects.is_empty() {
                    ui.weak("none in the recent log");
                }
                for row in effects {
                    event_link(ui, v, row);
                }
            });
        } else {
            ui.label("Outside recent 384 events");
        }
    }
    if let Some(order) = f
        .cart_freight
        .as_ref()
        .filter(|c| v.story_order == Some(c.order))
    {
        ui.separator();
        cart_order_view(ui, v, feed, order);
    } else if v.story_order.is_some() {
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong("Supply story");
            if ui.button("Close story").clicked() {
                v.story_order = None;
            }
        });
        let story = v.story_events.clone();
        for (stage, missing) in [
            (sim_core::Supply::Asked, "Request not in the recent log"),
            (sim_core::Supply::Lifted, "No pickup recorded yet"),
            (sim_core::Supply::Delivered, "No delivery recorded yet"),
        ] {
            if let Some(e) = story.iter().find(
                |e| matches!(e.payload, sim_core::Payload::Supply { stage: s, .. } if s == stage),
            ) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(&e.detail);
                    if ui
                        .link(format!("Follow {}", d.people[e.actor].name))
                        .clicked()
                    {
                        navigation::change_camera(v, |v| select_resident(v, feed, e.actor));
                        v.follow = true;
                        v.zoom = 45.;
                    }
                    if ui.link("Go to place").clicked() {
                        open_room(v, feed, e.room, Some(70.));
                    }
                });
            } else {
                ui.weak(missing);
            }
        }
        if story.iter().any(|e| matches!(e.payload, sim_core::Payload::Supply { stage: sim_core::Supply::Delivered, to, .. } if Some(to) == f.light_station)) {
                    ui.label(RichText::new(light_effect(d, f)).color(GOLD));
                }
    }
    if let Some(report) = v.story_report {
        harbor_story_view(ui, v, feed, report);
    }
    crate::scenario::section(ui, v, feed);
    let matches = |s: &str, q: &str| s.to_lowercase().contains(&q.to_lowercase());
    for e in &f.events {
        let actor = &d.people[e.actor].name;
        let room = &d.rooms[e.room].name;
        let who = e.peer.map_or_else(
            || actor.clone(),
            |j| format!("{actor} / {}", d.people[j].name),
        );
        if e.time < v.after.parse().unwrap_or(0)
            || !matches(&who, &v.person)
            || !matches(room, &v.place)
            || !matches(&e.kind, &v.kind)
        {
            continue;
        }
        if ui
            .selectable_label(
                Some(e.id) == v.event,
                format!(
                    "#{}   {}   {}   {}   {}   {}",
                    e.id,
                    event_time(e.time, f.minute),
                    who,
                    room,
                    e.kind,
                    e.detail.split('|').next().unwrap()
                ),
            )
            .on_hover_text(format!("Simulation minute {}", e.time))
            .clicked()
        {
            v.event_back.clear();
            v.event = Some(e.id)
        }
    }
}




/// An open ferry's status in words. In clear weather, or with no authored fog
/// delay, it is plain "open": the light changes nothing then. In fog it names
/// what a crossing starting now loses and whether Storm Cape Light's stocked
/// lamp is halving it, from the sim's own crossing rule.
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

/// What a lamp on Storm Cape Light's shelf does for the ferries right now,
/// shown under a followed supply story once its lamp has been delivered.
fn light_effect(d: &sim_core::Content, f: &bridge::Frame) -> String {
    let crossing = f
        .ferry_fog
        .iter()
        .find(|row| row.2 > 0)
        .map(|&(ferry, applied, unlit)| {
            let room = &d.rooms[ferry];
            let route = format!(
                "{} / {}",
                d.settlements[d.district(room.parent)].name,
                d.settlements[d.district(ferry)].name
            );
            (route, applied, unlit)
        });
    match (f.light_lit, crossing) {
        (false, _) => "The lamp is used up: the tower is dark again and ferries pay the whole fog delay"
            .to_owned(),
        (true, Some((route, applied, unlit))) => {
            format!("The lamp is lit: in this fog the {route} ferry loses {applied} min, not {unlit}")
        }
        (true, None) => {
            "The lamp is lit: no fog now, so the ferries cross as usual; in fog they lose half the delay"
                .to_owned()
        }
    }
}
