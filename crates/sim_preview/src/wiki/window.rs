//! The wiki as a page on a screen: pale paper, blue links, red links for
//! pages nobody has written yet, the way such things looked when people
//! first made them for one another.
use super::pages::{self, HOME, Kind, Page, Span, TINS};
use super::{Place, Places};
use crate::{Feed, View, bridge::Cmd, icons, observer::Watch};
use bevy::prelude::Vec3;
use bevy_egui::egui::{self, Color32 as C, RichText, Sense, pos2, vec2};
use sim_core::wiki::{Known, Lead, Leaf};

const PAPER: C = C::from_rgb(0xF4, 0xEF, 0xDD);
const INK: C = C::from_rgb(0x2A, 0x26, 0x20);
const FAINT: C = C::from_rgb(0x6C, 0x66, 0x57);
const RULE: C = C::from_rgb(0xC6, 0xBD, 0xA0);
const BLUE: C = C::from_rgb(0x1F, 0x45, 0xA8);
const RED: C = C::from_rgb(0xB2, 0x36, 0x2A);
const STUB: C = C::from_rgb(0xEC, 0xDF, 0xA8);

/// What a click on the page asks for.
enum Ask {
    Page(Option<String>),
    Back,
    Close,
    Follow(usize),
    Lens(Vec3, f32),
}

fn link(ui: &mut egui::Ui, words: &str, ink: C) -> bool {
    ui.add(egui::Label::new(RichText::new(words).color(ink).underline()).sense(Sense::click()))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn words(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).color(INK));
}

fn faint(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).color(FAINT).size(12.5));
}

fn rule(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 7.), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, egui::Stroke::new(1_f32, RULE));
}

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(10.);
    ui.label(RichText::new(text).color(INK).size(17.).strong());
    rule(ui);
}

/// The ink a link to a page is written in.
fn ink(feed: &Feed, page: &str) -> C {
    match feed.view.wiki.known(page) {
        Some(Known::Seen | Known::Been) => BLUE,
        _ => RED,
    }
}

/// One paragraph with its links. Returns the page a click asked for.
fn paragraph(ui: &mut egui::Ui, feed: &Feed, text: &str) -> Option<String> {
    let mut asked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.;
        for span in pages::spans(text) {
            match span {
                Span::Text(t) => words(ui, t),
                Span::Link { page, words } => {
                    if link(ui, words, ink(feed, page)) {
                        asked = Some(page.to_string());
                    }
                }
            }
        }
    });
    ui.add_space(6.);
    asked
}

/// A paragraph whose links open their pages.
fn para(ui: &mut egui::Ui, feed: &Feed, text: &str, ask: &mut Option<Ask>) {
    if let Some(next) = paragraph(ui, feed, text) {
        *ask = Some(Ask::Page(Some(next)));
    }
}

fn stage(known: Known) -> &'static str {
    match known {
        Known::Heard => "no page yet",
        Known::Seen => "stub",
        Known::Been => "written",
    }
}

/// "about 3½ km north-east of".
fn bearing(from: Vec3, to: Vec3) -> String {
    let (east, south) = (to.x - from.x, to.z - from.z);
    let m = east.hypot(south);
    let turn = (east.atan2(-south).to_degrees() + 360.) % 360.;
    let point = ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"]
        [((turn + 22.5) / 45.) as usize % 8];
    let far = if m < 950. {
        format!("{} metres", ((m / 100.).round() * 100.).max(100.) as u32)
    } else {
        let halves = (m / 500.).round() as u32;
        match (halves / 2, halves % 2) {
            (k, 0) => format!("{k} km"),
            (k, _) => format!("{k}½ km"),
        }
    };
    format!("about {far} {point} of")
}

fn name(feed: &Feed, who: usize) -> &str {
    feed.data.people.get(who).map_or("Somebody", |p| p.name.as_str())
}

/// How the name first came up, in a sentence.
fn came_up(feed: &Feed, leaf: &Leaf) -> String {
    let when = leaf.at.iter().flatten().min().map(|&t| crate::chronicle::clock(t)).unwrap_or_default();
    match &leaf.lead {
        Lead::Page(from) => format!("The name came up on the page for {from} ({when})."),
        Lead::Said(who) => format!("{} said the name within your hearing ({when}).", name(feed, *who)),
        Lead::Sight => format!("You came on it with no name to go on ({when})."),
    }
}

fn front(ui: &mut egui::Ui, feed: &Feed) -> Option<Ask> {
    let mut ask = None;
    let wiki = &feed.view.wiki;
    ui.label(RichText::new("Island Wiki").color(INK).size(27.).strong());
    faint(ui, "Places on the Isle of Tango, written up by going and looking.");
    rule(ui);
    words(
        ui,
        "A page is started when you make a place out from a distance, and written when you are there, \
         by lens or on the bot's wheels. A name in red is a place this wiki has heard of and not seen. \
         The map will tell you where it is. It will not tell you what is there.",
    );
    // What has changed lately: stages reached, tins found, names signed.
    let mut changes: Vec<(u64, String, String)> = vec![];
    for l in &wiki.leaves {
        for (stage, what) in [(1, "stub started from a distance"), (2, "page written")] {
            if let Some(t) = l.at[stage] {
                changes.push((t, l.page.clone(), what.into()));
            }
        }
        if let Some(t) = l.tin {
            changes.push((t, l.page.clone(), "tin found".into()));
            for s in wiki.book(&l.page).take(3) {
                changes.push((s.at, l.page.clone(), format!("{} signed the tin", name(feed, s.who))));
            }
        }
    }
    changes.sort_by(|a, b| b.0.cmp(&a.0));
    if !changes.is_empty() {
        heading(ui, "Recent changes");
        for (t, page, what) in changes.iter().take(9) {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.;
                ui.label(RichText::new(format!("{} · ", crate::chronicle::clock(*t))).color(FAINT));
                if link(ui, page, ink(feed, page)) {
                    ask = Some(Ask::Page(Some(page.clone())));
                }
                ui.label(RichText::new(format!(" · {what}")).color(INK));
            });
        }
    }
    for (title, level, none) in [
        ("Written", Known::Been, ""),
        ("Stubs", Known::Seen, ""),
        ("Heard of, not seen", Known::Heard, "Nothing. Every name you know, you have looked at."),
    ] {
        let mut pages: Vec<&Leaf> = wiki.leaves.iter().filter(|l| l.known == level).collect();
        if pages.is_empty() && none.is_empty() {
            continue;
        }
        pages.sort_by(|a, b| a.page.cmp(&b.page));
        heading(ui, title);
        if pages.is_empty() {
            faint(ui, none);
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.;
            for (i, l) in pages.iter().enumerate() {
                if i > 0 {
                    ui.label(RichText::new("  ·  ").color(FAINT));
                }
                let fresh = !l.read && level > Known::Heard;
                if link(ui, &l.page, ink(feed, &l.page)) {
                    ask = Some(Ask::Page(Some(l.page.clone())));
                }
                if fresh {
                    ui.label(RichText::new(" new").color(RED).size(11.5));
                }
            }
        });
    }
    ask
}

fn page(ui: &mut egui::Ui, v: &View, feed: &Feed, places: &Places, p: &'static Page) -> Option<Ask> {
    let mut ask = None;
    let wiki = &feed.view.wiki;
    let leaf = wiki.leaf(p.title);
    let level = leaf.map(|l| l.known);
    let place: Option<&Place> = places.of(p.title);
    ui.label(RichText::new(p.title).color(INK).size(27.).strong());
    faint(ui, &match level {
        Some(k) => format!("{} · {}", p.kind.label(), stage(k)),
        None => p.kind.label().to_string(),
    });
    rule(ui);
    match level {
        None | Some(Known::Heard) => {
            words(ui, "There is no page here yet.");
            ui.add_space(6.);
            if let Some(l) = leaf {
                words(ui, &came_up(feed, l));
                ui.add_space(6.);
            }
            // Where to look, as well as a map would say it.
            let from = leaf
                .and_then(|l| if let Lead::Page(from) = &l.lead { places.of(from) } else { None })
                .or_else(|| places.of(HOME));
            if let (Some(from), Some(place)) = (from, place)
                && from.page.title != p.title
            {
                words(ui, &format!("Going by the map, it is {} {}.", bearing(from.at, place.at), from.page.title));
                ui.add_space(6.);
            }
            faint(ui, "A stub is started when you can make the place out. The page is written when you are there.");
        }
        Some(Known::Seen) => {
            egui::Frame::new().fill(STUB).inner_margin(8).corner_radius(3).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let day = leaf.and_then(|l| l.at[1]).map(crate::chronicle::clock).unwrap_or_default();
                ui.label(
                    RichText::new(format!("This page is a stub, started from a distance ({day}). Somebody should go and look."))
                        .color(INK)
                        .italics(),
                );
            });
            ui.add_space(8.);
            para(ui, feed, p.afar, &mut ask);
            if let (Some(home), Some(place)) = (places.of(HOME), place)
                && p.title != HOME
            {
                words(ui, &format!("It is {} {}.", bearing(home.at, place.at), HOME));
            }
        }
        Some(Known::Been) => {
            for text in p.body {
                para(ui, feed, text, &mut ask);
            }
        }
    }
    if level >= Some(Known::Seen) && !p.wheels.is_empty() {
        heading(ui, if p.kind == Kind::Custom && p.title == TINS { "Finding one" } else { "For wheels" });
        words(ui, p.wheels);
        if p.title != TINS && level == Some(Known::Been) {
            faint(ui, if leaf.is_some_and(|l| l.driven) { "The bot has stood here." } else { "The bot has not been here." });
        }
    }
    if level == Some(Known::Been)
        && let Some(place) = place
    {
        if place.cairn.is_some() {
            heading(ui, "The tin");
            match leaf.and_then(|l| l.tin) {
                None => {
                    para(ui, feed, "There is a cairn here with a rag on a stick. This wiki has not been close enough to copy out the notebook. See [[The tins]].", &mut ask);
                }
                Some(found) => {
                    if !p.tin.is_empty() {
                        para(ui, feed, p.tin, &mut ask);
                    }
                    // A party that came together reads as one line.
                    let mut parties: Vec<(u64, Vec<usize>)> = vec![];
                    for s in wiki.book(p.title) {
                        match parties.iter_mut().find(|(t, _)| t / 1440 == s.at / 1440) {
                            Some((t, who)) => {
                                *t = (*t).min(s.at);
                                if !who.contains(&s.who) {
                                    who.push(s.who);
                                }
                            }
                            None => parties.push((s.at, vec![s.who])),
                        }
                    }
                    let any = !parties.is_empty();
                    for (at, who) in parties.iter().take(8) {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.;
                            ui.label(RichText::new(format!("{} · ", crate::chronicle::clock(*at))).color(FAINT));
                            for (n, &i) in who.iter().rev().enumerate() {
                                if n > 0 {
                                    let last = n + 1 == who.len();
                                    ui.label(RichText::new(if last { " and " } else { ", " }).color(INK));
                                }
                                if link(ui, name(feed, i), BLUE) {
                                    ask = Some(Ask::Follow(i));
                                }
                            }
                        });
                    }
                    if !any {
                        faint(ui, &format!("Nobody has signed since the tin was found ({}).", crate::chronicle::clock(found)));
                    }
                }
            }
        }
        if !place.rooms.is_empty() {
            let d = &feed.data;
            let here: Vec<usize> = feed
                .view
                .poses
                .iter()
                .enumerate()
                .filter(|(i, pose)| *i < d.people.len() && place.rooms.contains(&pose.room) && pose.act != sim_core::Act::Travel)
                .map(|(i, _)| i)
                .collect();
            heading(ui, "Here now");
            if here.is_empty() {
                faint(ui, "Nobody.");
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.;
                    let shown = if p.kind == Kind::Settlement { 6 } else { 12 };
                    if here.len() > shown {
                        ui.label(RichText::new(format!("{} people, among them ", here.len())).color(INK));
                    }
                    for (n, &i) in here.iter().take(shown).enumerate() {
                        if n > 0 {
                            ui.label(RichText::new(", ").color(INK));
                        }
                        if link(ui, name(feed, i), BLUE) {
                            ask = Some(Ask::Follow(i));
                        }
                    }
                    ui.label(RichText::new(".").color(INK));
                });
            }
            let book = &feed.view.chronicle;
            let mut lately: Vec<&crate::chronicle::Entry> =
                place.rooms.iter().filter_map(|j| book.accounts.rooms.get(j)).flatten().collect();
            lately.sort_by(|a, b| b.time.cmp(&a.time));
            lately.dedup_by_key(|e| e.event);
            if !lately.is_empty() {
                heading(ui, "Lately");
                for e in lately.iter().take(5) {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.;
                        ui.label(RichText::new(format!("{} · ", crate::chronicle::clock(e.time))).color(FAINT));
                        ui.label(RichText::new(&e.sentence).color(INK));
                    });
                    ui.add_space(2.);
                }
            }
        }
        if !v.atlas && !v.rover.active && p.reach > 0. {
            ui.add_space(10.);
            if link(ui, "Take the lens there", BLUE) {
                ask = Some(Ask::Lens(place.at, p.reach));
            }
        }
    }
    if let Some(l) = leaf.filter(|l| l.known > Known::Heard) {
        ui.add_space(12.);
        rule(ui);
        faint(ui, &came_up(feed, l));
    }
    ask
}

/// The wiki window.
pub(super) fn show(ctx: &egui::Context, v: &mut View, feed: &Feed, watch: &mut Watch, places: &Places) {
    let screen = ctx.content_rect();
    let size = vec2(520f32.min(screen.width() - 120.), (screen.height() - 90.).clamp(300., 640.));
    let mut ask = None;
    let current = v.wiki.page.as_deref().and_then(pages::page);
    egui::Window::new("Island Wiki")
        .id(egui::Id::new("island wiki"))
        .title_bar(false)
        .resizable(false)
        .default_pos(pos2(screen.right() - size.x - 64., screen.top() + 54.))
        .fixed_size(size)
        .frame(
            egui::Frame::new()
                .fill(PAPER)
                .inner_margin(egui::Margin::symmetric(18, 12))
                .corner_radius(5)
                .shadow(egui::epaint::Shadow { offset: [0, 5], blur: 18, spread: 0, color: C::from_black_alpha(110) }),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.;
                let (mark, _) = ui.allocate_exact_size(vec2(16., 16.), Sense::hover());
                ui.painter().extend(icons::shapes(icons::Icon::Cairn, mark, FAINT));
                if current.is_some() && link(ui, "Main page", BLUE) {
                    ask = Some(Ask::Page(None));
                }
                if !v.wiki.trail.is_empty() && link(ui, "Back", BLUE) {
                    ask = Some(Ask::Back);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if link(ui, "Close (K)", FAINT) {
                        ask = Some(Ask::Close);
                    }
                });
            });
            rule(ui);
            egui::ScrollArea::vertical()
                .id_salt(("wiki page", v.wiki.page.clone()))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.;
                    let asked = match current {
                        Some(p) => page(ui, v, feed, places, p),
                        None => front(ui, feed),
                    };
                    ask = asked.or(ask.take());
                    ui.add_space(8.);
                });
        });
    // A page read is no longer news.
    if let Some(p) = current
        && feed.view.wiki.leaf(p.title).is_some_and(|l| !l.read)
        && v.wiki.read_sent.as_deref() != Some(p.title)
        && feed.input.try_send(Cmd::WikiRead(p.title.into())).is_ok()
    {
        v.wiki.read_sent = Some(p.title.into());
    }
    match ask {
        Some(Ask::Page(next)) => {
            v.wiki.read_sent = None;
            v.wiki.read(next);
        }
        Some(Ask::Back) => {
            v.wiki.read_sent = None;
            v.wiki.back();
        }
        Some(Ask::Close) => v.wiki.open = false,
        Some(Ask::Follow(who)) => {
            v.wiki.open = false;
            crate::navigation::go(
                v,
                feed,
                watch,
                crate::navigation::Destination::Follow(who, None),
                crate::navigation::Source::Find,
            );
        }
        Some(Ask::Lens(at, reach)) => {
            v.wiki.open = false;
            if watch.auto {
                watch.stop_tour(v);
            }
            v.release_follow();
            v.embodiment = None;
            v.aim = at;
            v.focus = at;
            v.zoom = (reach * 2.2).clamp(150., 700.);
            v.span = v.zoom;
            v.inspect = false;
            v.room = None;
        }
        None => {}
    }
}

/// News as slips of the same paper, beside the rail's button when the
/// rail is up and at the top middle when it is not, and never over a film.
/// A click opens the page.
pub(super) fn slips(ctx: &egui::Context, v: &mut View, now: f64, film: bool) {
    let rail = v.wiki.rail.take();
    if v.wiki.slips.is_empty() || film {
        return;
    }
    let screen = ctx.content_rect();
    let width = 330f32.min(screen.width() - 140.);
    let at = match rail {
        // Above the button's own hint, which opens level with it.
        Some(r) => pos2(r.right() + 12., (r.center().y - 26.).min(screen.bottom() - 190.)),
        // At the wheel the street plan has the top corner: top middle.
        None => pos2(screen.center().x - width * 0.5, screen.top() + 14.),
    };
    let mut open = None;
    egui::Area::new(egui::Id::new("wiki slips")).order(egui::Order::Foreground).fixed_pos(at).show(ctx, |ui| {
        ui.spacing_mut().item_spacing.y = 5.;
        for s in &v.wiki.slips {
            // The last second is spent fading.
            let fade = ((s.until - now) as f32).clamp(0., 1.);
            let r = egui::Frame::new()
                .fill(PAPER.gamma_multiply(0.97 * fade))
                .inner_margin(egui::Margin::symmetric(11, 7))
                .corner_radius(4)
                .shadow(egui::epaint::Shadow { offset: [0, 3], blur: 10, spread: 0, color: C::from_black_alpha((80. * fade) as u8) })
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 7.;
                        let (mark, _) = ui.allocate_exact_size(vec2(15., 15.), Sense::hover());
                        ui.painter().extend(icons::shapes(icons::Icon::Cairn, mark, FAINT.gamma_multiply(fade)));
                        ui.label(RichText::new(&s.title).color(INK.gamma_multiply(fade)).strong());
                        ui.label(RichText::new("Wiki · K").color(FAINT.gamma_multiply(fade)).size(11.5));
                    });
                    ui.label(RichText::new(&s.line).color(INK.gamma_multiply(fade)).size(13.));
                })
                .response
                .interact(Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if r.clicked() {
                open = Some(s.title.clone());
            }
        }
    });
    if let Some(title) = open {
        v.wiki.slips.clear();
        v.wiki.read(Some(title));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lead_says_which_way_and_how_far() {
        let home = Vec3::ZERO;
        assert_eq!(bearing(home, Vec3::new(3300., 0., -2500.)), "about 4 km north-east of");
        assert_eq!(bearing(home, Vec3::new(-2400., 0., 6100.)), "about 6½ km south of");
        assert_eq!(bearing(home, Vec3::new(580., 0., 500.)), "about 800 metres south-east of");
        assert_eq!(bearing(home, Vec3::new(-8700., 0., 800.)), "about 8½ km west of");
    }
}
