//! The island map: settlements, places, paths and ferries, drawn through the
//! main Preview camera and clickable.
use super::*;
use crate::bridge::crossings;
use crate::navigation::{self, Destination, Source};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Layer {
    #[default]
    Towns,
    Routes,
    Nature,
}

/// One invitation per district. Prefer a shared moment to a routine job,
/// and avoid sending the viewer to someone already leaving the scene.
pub(super) fn scenes(feed: &Feed) -> Vec<Option<usize>> {
    let d = &feed.data;
    let f = &feed.view;
    let mut best = vec![None; d.settlements.len()];
    for (i, pose) in f.poses.iter().enumerate() {
        if !d.people[i].is_active()
            || pose.start > f.minute
            || pose.end <= f.minute
            || pose.voyage.is_some()
            || pose.room >= d.rooms.len()
        {
            continue;
        }
        let rank = if pose.meeting.is_some_and(|(_, here)| here) {
            6
        } else if social_partner(f, i).is_some() {
            5
        } else if pose.family_care.is_some() || pose.angling.is_some() || pose.wildwatch.is_some() {
            4
        } else {
            match pose.act {
                Act::Personal if pose.hobby.is_some() || pose.chore.is_some() => 3,
                Act::MendBoat | Act::Assist => 2,
                Act::Work | Act::Eat => 1,
                _ => continue,
            }
        };
        let slot = &mut best[d.district(pose.room)];
        let candidate = (rank, pose.end, i);
        *slot = Some(slot.map_or(candidate, |old| candidate.max(old)));
    }
    best.into_iter().map(|v| v.map(|(_, _, i)| i)).collect()
}

pub(super) fn invitation(feed: &Feed, i: usize) -> String {
    let d = &feed.data;
    let action = if let Some((other, true)) = feed.view.poses[i].meeting {
        format!("is waiting for {}", d.people[other].name)
    } else {
        observer::news::doing(d, &feed.view, i)
    };
    format!("{} {action}", d.people[i].name)
}

fn leave_map(v: &mut View) {
    v.ferry = None;
    v.room = None;
    v.peek = None;
    v.peek_ferry = None;
    v.inspect = false;
    v.atlas = false;
}

pub(crate) fn visit_town(
    v: &mut View,
    feed: &Feed,
    watch: &mut observer::Watch,
    arrivals: Option<&crate::landmark::Arrivals>,
    town: usize,
) {
    navigation::jump(v, watch, |v, _| {
        frame_settlement(v, feed, arrivals, town);
        leave_map(v);
    });
}

pub(super) fn window(
    ui: &mut egui::Ui,
    v: &mut View,
    feed: &Feed,
    watch: &mut observer::Watch,
    arrivals: Option<&crate::landmark::Arrivals>,
    project: impl Fn(Vec3) -> Option<Pos2>,
) -> bool {
    let d = &feed.data;
    let mut boat = None;
    let mut follow_resident = None;
    let mut town_jump = None;
    let mut landing_jump = None;
    let subject = if let Some(s) = v.ferry.and_then(|id| feed.fleet.live.get(&id)) {
        Some(("Passenger ferry".to_owned(), s.deck()))
    } else if let Some(room) = v.room {
        d.rooms.get(room).map(|r| (r.name.clone(), center(r)))
    } else if v.selected < feed.view.poses.len() {
        d.people
            .get(v.selected)
            .map(|p| (p.name.clone(), location(feed, p.id)))
    } else {
        None
    };
    let ctx = ui.ctx().clone();
    let ferries: Vec<_> = d
        .rooms
        .iter()
        .enumerate()
        .filter(|(id, room)| {
            matches!(room.portal, sim_core::Portal::Ferry)
                && d.district(room.parent) != d.district(*id)
        })
        .collect();
    let mut map_rect = ctx.available_rect();
    map_rect.max.x = ui.max_rect().left();
    let key = ui.id().with("island map layer");
    let mut layer = ctx.data(|m| m.get_temp::<Layer>(key)).unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        for (tab, name) in [(Layer::Towns,"Towns"), (Layer::Routes,"Routes"), (Layer::Nature,"Nature")] {
            ui.selectable_value(&mut layer, tab, name);
        }
    });
    ctx.data_mut(|m| m.insert_temp(key, layer));
    ui.add_space(6.);
    let footpaths = v.span < FOOTPATH_SPAN;
    let mut highlighted = None;
    let mut landmark_jump = None;
    egui::ScrollArea::vertical().id_salt(layer as u8).show(ui, |ui| {
        if let Some((name, _)) = &subject {
            ui.colored_label(GOLD, format!("Gold ring · {name}"));
        }
        if layer == Layer::Towns {
            ui.weak("Visit a town or follow someone there.");
            for (town, scene) in scenes(feed).into_iter().enumerate() {
                ui.add_space(6.);
                let title = ui.link(RichText::new(&d.settlements[town].name).size(18.).color(MINT));
                let mut over = title.hovered();
                if title.clicked() {
                    town_jump = Some(town);
                }
                if let Some(i) = scene {
                    let row = ui.add(egui::Label::new(invitation(feed, i)).wrap().sense(egui::Sense::click()))
                        .on_hover_text(format!("Follow {}", d.people[i].name));
                    over |= row.hovered();
                    if row.clicked() {
                        follow_resident = Some(i);
                    }
                }
                if over {
                    highlighted = Some(Pin::Town(town));
                }
            }
            ui.separator();
            for id in place_names(feed) {
                let row = ui.link(RichText::new(&d.rooms[id].name).color(GOLD));
                if row.hovered() {
                    highlighted = Some(Pin::Place(id));
                }
                if row.clicked() {
                    landing_jump = Some(id);
                }
            }
            return;
        }
        if layer == Layer::Nature {
            ui.heading("Wildlife");
            for &(habitat, visibility) in &feed.view.wildlife {
                let row = ui.link(format!("{} · {}", habitat.fauna.display_name(), visibility.caption()));
                if row.hovered() {
                    highlighted = Some(Pin::Wild(habitat.room));
                }
                if row.clicked() {
                    landing_jump = Some(habitat.room);
                }
            }
            ui.heading("Landmarks");
            for (id, mark) in d.landmarks.iter().enumerate() {
                let row = ui.link(&mark.name);
                if row.hovered() {
                    highlighted = Some(Pin::Landmark(id));
                }
                if row.clicked() {
                    landmark_jump = Some(id);
                }
            }
            return;
        }
        ui.weak("Point to a route to see where it leads.");
        let closed = ferries.iter().any(|(id, _)| departure_status(d, &feed.view, *id).0 == CLOSED);
        legend(ui, closed, footpaths);
        for &(id, room) in &ferries {
            ui.separator();
            let (tint, status) = departure_status(d, &feed.view, id);
            let trips = feed.fleet.live.values().filter(|s| s.id.service == id);
            let aboard: usize = trips.clone().map(|s| s.riders.len()).sum();
            ui.colored_label(
                tint,
                format!(
                    "{} ↔ {} ferry · {status}",
                    d.settlements[d.district(room.parent)].name,
                    d.settlements[d.district(id)].name
                ),
            );
            if aboard == 0 {
                ui.weak("Nobody is crossing just now.");
            }
            for s in trips.filter(|s| !s.riders.is_empty()) {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .small_button(format!("Follow the {} ferry", time_of_day(s.id.start)))
                        .clicked()
                    {
                        boat = Some(s);
                    }
                    for &resident in &s.riders {
                        if ui
                            .link(&d.people[resident].name)
                            .on_hover_text("Follow this passenger")
                            .clicked()
                        {
                            follow_resident = Some(resident);
                        }
                    }
                });
            }
        }
    });
    let p = ctx
        .layer_painter(egui::LayerId::background())
        .with_clip_rect(map_rect);
    let xy = |x: f64, z: f64| {
        let height = crate::terrain::surface(&feed.ground, x, z).max(0.) as f32;
        project(Vec3::new(x as f32, height, z as f32))
    };
    let hover = (!ctx.is_pointer_over_area())
        .then(|| ctx.pointer_hover_pos())
        .flatten()
        .filter(|point| map_rect.contains(*point));
    let clicked = hover.filter(|_| ctx.input(|i| i.pointer.primary_clicked()));
    let mut pins = Vec::new();
    let mut route_hit = None;
    let mut route_distance = 7.;
    let mut route = |room, points: Vec<Pos2>, stroke: egui::Stroke| {
        if let Some(pt) = clicked {
            let distance = near_line(&points, pt);
            if distance < route_distance {
                route_distance = distance;
                route_hit = Some(room);
            }
        }
        if points.len() >= 2 {
            p.add(egui::Shape::line(points, stroke));
        }
    };
    let mut hover_text = None;
    let mut road_hit = None;
    if layer == Layer::Routes {
        // Trails lie under the roads: where a road took the old line, the road shows.
        for (id, room) in d
            .rooms
            .iter()
            .enumerate()
            .filter(|(_, r)| matches!(r.portal, sim_core::Portal::Trail))
        {
            if room.trail.is_empty() {
                continue;
            }
            let points: Vec<Pos2> = room
                .trail
                .iter()
                .filter_map(|&[x, y, z]| project(crate::world([x, y, z])))
                .collect();
            dashed(&p, &points, 5., 4., (1.8, TRAIL));
            if let Some(pt) = hover
                && near_line(&points, pt) < 5.
            {
                hover_text = Some((format!("Trail to {}", room.name), TRAIL));
            }
            // The dashes are drawn above; this registers the click.
            route(id, points, egui::Stroke::NONE);
        }
        use sim_core::geography::network::Class;
        // Casings first, so a junction reads as one road and not a knot.
        let roads: Vec<(Class, Vec<Pos2>, &sim_core::geography::network::Route)> = feed
            .network
            .routes
            .iter()
            .map(|r| (r.class, r.points.iter().filter_map(|&at| project(crate::world(at))).collect(), r))
            .collect();
        for (class, points, _) in &roads {
            if points.len() >= 2 {
                p.add(egui::Shape::line(points.clone(), (road_width(*class) + 2.2, CASING)));
            }
        }
        for (class, points, r) in &roads {
            if points.len() < 2 {
                continue;
            }
            p.add(egui::Shape::line(points.clone(), (road_width(*class), ROAD)));
            if let Some(pt) = hover
                && near_line(points, pt) < 5.
            {
                if clicked.is_some() {
                    road_hit = road_position(&r.points, &project, pt);
                }
                let kind = if *class == Class::Road { "Road" } else { "Track" };
                hover_text = Some((
                    format!("{kind} · {} to {} · {:.1} km", r.from, r.to, r.length_m / 1000.),
                    ROAD,
                ));
            }
        }
        // Open ground is drawn from the tread walkers have left on it, so an
        // unused or barred line stays a dashed ghost while a chosen one
        // thickens into a path over the days.
        for c in (0..d.crossings().len()).filter(|_| footpaths) {
            let surface = crossings::line_surface(d, &feed.view.surfaces, c);
            let wear = crossings::Wear::of(surface.tread);
            let mut points = Vec::new();
            for &id in &d.crossings()[c].segments {
                let street = &d.streets()[id];
                if points.is_empty() {
                    points.extend(project(crate::world(street.a)));
                }
                points.extend(project(crate::world(street.b)));
            }
            if points.len() < 2 {
                continue;
            }
            let room = d.crossings()[c].a;
            match wear {
                crossings::Wear::Unworn => {
                    for pair in points.windows(2) {
                        let (a, b) = (pair[0], pair[1]);
                        let dashes = (a.distance(b) / 6.).ceil().max(1.) as usize;
                        for k in (0..dashes).step_by(2) {
                            let t = |k: usize| (k as f32 / dashes as f32).min(1.);
                            p.line_segment([a.lerp(b, t(k)), a.lerp(b, t(k + 1))], (1., UNWORN));
                        }
                    }
                    // Still clickable: an invisible stroke registers the hit.
                    route(room, points.clone(), egui::Stroke::NONE);
                }
                crossings::Wear::Faint => route(
                    room,
                    points.clone(),
                    egui::Stroke::new(1. + surface.tread as f32 / 60., FAINT),
                ),
                crossings::Wear::Desire => {
                    route(room, points.clone(), egui::Stroke::new(3_f32, DESIRE))
                }
            }
            if let Some(pt) = hover
                && near_line(&points, pt) < 6.
            {
                let x = &d.crossings()[c];
                label(
                    &p,
                    pt - egui::vec2(0., 14.),
                    &format!(
                        "{} ↔ {} · {}",
                        d.rooms[x.a].name,
                        d.rooms[x.b].name,
                        wear.label()
                    ),
                    match wear {
                        crossings::Wear::Unworn => UNWORN,
                        crossings::Wear::Faint => FAINT,
                        crossings::Wear::Desire => DESIRE,
                    },
                );
            }
        }
    }

    if layer == Layer::Routes {
        for &(id, room) in &ferries {
            let lane = ferry::lane(d, &feed.fleet.piers, id);
            let points: Vec<Pos2> = lane
                .points()
                .iter()
                .filter_map(|&[x, y, z]| project(crate::world([x, y, z])))
                .collect();
            let (tint, status) = departure_status(d, &feed.view, id);

            dashed(&p, &points, 9., 6., (2.2, tint));
            if let Some(pt) = hover
                && near_line(&points, pt) < 5.
            {
                let from = &d.settlements[d.district(room.parent)].name;
                let to = &d.settlements[d.district(id)].name;
                hover_text = Some((format!("{from} ↔ {to} · {status}"), tint));
            }
            route(id, points, egui::Stroke::NONE);
        }
        for sailing in feed.fleet.live.values() {
            let at = sailing.hull.translation;
            let Some(c) = project(at) else { continue };
            boat_mark(&p, c);
            if !sailing.riders.is_empty() && clicked.is_some_and(|pt| pt.distance(c) <= 7.) {
                boat = Some(sailing);
            }
        }
    }
    if layer == Layer::Nature {
        for &(habitat, visibility) in &feed.view.wildlife {
            let [x, y, _] = habitat.center;
            if let Some(at) = xy(x, y) {
                pins.push((
                    Pin::Wild(habitat.room),
                    at,
                    habitat.fauna.display_name().to_string(),
                    Some(visibility.caption()),
                ));
            }
        }
        for (id, mark) in d.landmarks.iter().enumerate() {
            if let Some(at) = xy(mark.x, mark.y) {
                pins.push((Pin::Landmark(id), at, mark.name.clone(), None));
            }
        }
    } else {
        for (id, town) in d.settlements.iter().enumerate() {
            if let Some(at) = project(center(&d.rooms[d.center(id)])) {
                pins.push((Pin::Town(id), at, town.name.clone(), None));
            }
        }
        if layer == Layer::Towns {
            for id in place_names(feed) {
                let r = &d.rooms[id];
                if let Some(at) = xy(r.x, r.y) {
                    pins.push((Pin::Place(id), at, r.name.clone(), None));
                }
            }
        }
    }
    if let Some(pin) = draw_pins(&p, &pins, hover, highlighted) {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        hover_text = None;
        road_hit = None;
        if clicked.is_some() {
            match pin {
                Pin::Town(id) => town_jump = Some(id),
                Pin::Place(id) | Pin::Wild(id) => landing_jump = Some(id),
                Pin::Landmark(id) => landmark_jump = Some(id),
            }
        }
    } else if boat.is_none() && landing_jump.is_none() {
        landing_jump = route_hit;
    }
    if let Some((_, at)) = subject
        && let Some(c) = project(at)
    {
        watching_mark(&p, c, 11.);
    }
    if let Some(pt) = hover
        && let Some((text, ink)) = &hover_text
    {
        label(&p, pt - egui::vec2(0., 16.), text, *ink);
    }
    let handled = clicked.is_some() || town_jump.is_some() || landing_jump.is_some()
        || landmark_jump.is_some() || boat.is_some() || follow_resident.is_some();
    let site = landmark_jump.map(|id| {
        let mark = &d.landmarks[id];
        let h = crate::terrain::surface(&feed.ground, mark.x, mark.y).max(0.);
        crate::world([mark.x, mark.y, h])
    }).or(road_hit.filter(|_| boat.is_none() && landing_jump.is_none()));
    if let Some(at) = site {
        navigation::jump(v, watch, |v, _| {
            focus(v, at, 240.);
            v.tilt = 0.78;
            leave_map(v);
        });
    } else if let Some(town) = town_jump {
        visit_town(v, feed, watch, arrivals, town);
    } else if let Some(room) = landing_jump {
        navigation::go(v, feed, watch, Destination::Room(room, 72.), Source::Chart);
    } else if let Some(s) = boat {
        navigation::jump(v, watch, |v, _| show_ferry(v, feed, s));
    } else if let Some(id) = follow_resident {
        navigation::go(
            v,
            feed,
            watch,
            Destination::Follow(id, Some(18.)),
            Source::WatchActivity,
        );
        v.tilt = 0.58;
        v.quiet_ui = false;
        v.conversation_cues = true;
    }
    handled
}

/// Past this span the worn footpaths between neighbours are too small to read.
const FOOTPATH_SPAN: f32 = 6000.;
const CASING: C = C::from_rgb(22, 28, 38);
const ROAD: C = C::from_rgb(246, 242, 230);
const TRAIL: C = C::from_rgb(240, 196, 120);

fn road_width(class: sim_core::geography::network::Class) -> f32 {
    if class == sim_core::geography::network::Class::Road { 2.8 } else { 1.4 }
}

/// A broken line along `points`: `on` points drawn, `off` points skipped,
/// carried round the corners so the rhythm stays even.
fn dashed(p: &egui::Painter, points: &[Pos2], on: f32, off: f32, stroke: impl Into<egui::Stroke>) {
    let stroke = stroke.into();
    let dashes = dashes(points, on, off);
    for &[a, b] in &dashes {
        p.line_segment([a, b], (stroke.width + 2., CASING));
    }
    for &[a, b] in &dashes {
        p.line_segment([a, b], stroke);
    }
}

fn dashes(points: &[Pos2], on: f32, off: f32) -> Vec<[Pos2; 2]> {
    let mut out = Vec::new();
    // Distance into the current on-off period.
    let mut phase = 0.;
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let len = a.distance(b);
        if len <= f32::EPSILON {
            continue;
        }
        let mut t = 0.;
        while len - t > 1e-4 {
            let step = if phase < on { on - phase } else { on + off - phase }.min(len - t);
            if phase < on {
                out.push([a.lerp(b, t / len), a.lerp(b, (t + step) / len)]);
            }
            t += step;
            phase += step;
            if phase >= on + off - 1e-4 {
                phase = 0.;
            }
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pin {
    Town(usize),
    Place(usize),
    Landmark(usize),
    Wild(usize),
}

type Marker = (Pin, Pos2, String, Option<&'static str>);

/// Reserve the dots before laying out any text. For a group of neighbours
/// fan the names out in rows, joining each to its own location.
fn badge(at: Pos2, size: egui::Vec2, clip: egui::Rect, taken: &[egui::Rect], dots: usize) -> Option<egui::Rect> {
    let dx = size.x * 0.5 + 14.;
    let dy = size.y * 0.5 + 14.;
    let mut fallback = None;
    for row in 0..5 {
        let y = dy + row as f32 * (size.y + 5.);
        let side = y - dy;
        for (x, y) in [
            (0., -y), (0., y), (dx, side), (-dx, side), (dx, -side), (-dx, -side),
            (dx + 28., y), (-dx - 28., y), (dx + 28., -y), (-dx - 28., -y),
        ] {
            let rect = egui::Rect::from_center_size(at + egui::vec2(x, y), size);
            if clip.contains_rect(rect) && !taken.iter().any(|r| r.intersects(rect.expand(3.))) {
                // A label can be clear but hide the line to its neighbour.
                // Try the other directions before accepting a broken leader.
                let edge = rect.clamp(at);
                if !taken[dots..].iter().any(|r| r.intersects(egui::Rect::from_two_pos(at, edge))) {
                    return Some(rect);
                }
                fallback.get_or_insert(rect);
            }
        }
    }
    fallback
}

fn draw_pins(
    p: &egui::Painter,
    pins: &[Marker],
    hover: Option<Pos2>,
    highlighted: Option<Pin>,
) -> Option<Pin> {
    let clip = p.clip_rect().shrink(3.);
    let mut taken: Vec<_> = pins.iter().map(|(_, at, ..)| egui::Rect::from_center_size(*at, egui::vec2(18., 18.))).collect();
    let mut hit = hover.and_then(|pt| pins.iter().enumerate()
        .filter(|(_, (_, at, ..))| at.distance(pt) <= 10.)
        .min_by(|(_, a), (_, b)| a.1.distance(pt).total_cmp(&b.1.distance(pt)))
        .map(|(i, _)| i));
    let mut labels = Vec::new();
    for (i, (pin, at, name, _)) in pins.iter().enumerate() {
        if !clip.contains(*at) {
            continue;
        }
        let (ink, size) = match pin {
            Pin::Town(_) => (MINT, 17.),
            Pin::Place(_) => (GOLD, 14.),
            Pin::Landmark(_) => (C::WHITE, 14.),
            Pin::Wild(_) => (MINT, 16.),
        };
        let text = p.layout_no_wrap(name.clone(), FontId::proportional(size), ink);
        if let Some(rect) = badge(*at, text.size() + egui::vec2(16., 8.), clip, &taken, pins.len()) {
            taken.push(rect);
            if hover.is_some_and(|pt| rect.contains(pt)) {
                hit = Some(i);
            }
            let line = [*at, rect.clamp(*at)];
            p.line_segment(line, (3., CASING));
            p.line_segment(line, (1.4, ink));
            labels.push((i, rect, text));
        }
    }
    let active = |i: usize| hit == Some(i) || highlighted == Some(pins[i].0);
    for (i, (pin, at, ..)) in pins.iter().enumerate() {
        match pin {
            Pin::Town(_) => map_labels::town_mark(p, *at),
            Pin::Place(_) => place_mark(p, *at),
            Pin::Landmark(_) => landmark_mark(p, *at),
            Pin::Wild(_) => wildlife_mark(p, *at),
        }
        if active(i) {
            p.circle_stroke(*at, 9., (2., C::WHITE));
        }
    }
    for (i, rect, text) in &labels {
        if active(*i) {
            p.rect_filled(rect.expand(2.), 7., C::WHITE);
        }
        p.rect_filled(*rect, 6., theme::NIGHT);
        p.galley(rect.center() - text.size() * 0.5, text.clone(), C::WHITE);
    }
    if let (Some(i), Some(pt)) = (hit, hover) {
        let (_, _, name, detail) = &pins[i];
        if detail.is_some() || !labels.iter().any(|(j, ..)| *j == i) {
            let caption = detail.map_or_else(|| name.clone(), |s| format!("{name} · {s}"));
            label(p, pt - egui::vec2(0., 24.), &caption, C::WHITE);
        }
    }
    hit.map(|i| pins[i].0)
}

fn place_mark(p: &egui::Painter, c: Pos2) {
    let square = egui::Rect::from_center_size(c, egui::vec2(8., 8.));
    p.rect_filled(square.expand(1.5), 2., CASING);
    p.rect_filled(square, 1., GOLD);
}

fn landmark_mark(p: &egui::Painter, c: Pos2) {
    let diamond = |r: f32| {
        vec![c + egui::vec2(0., -r), c + egui::vec2(r, 0.), c + egui::vec2(0., r), c + egui::vec2(-r, 0.)]
    };
    p.add(egui::Shape::convex_polygon(diamond(5.5), CASING, egui::Stroke::NONE));
    p.add(egui::Shape::convex_polygon(diamond(3.5), C::WHITE, egui::Stroke::NONE));
}

fn wildlife_mark(p: &egui::Painter, c: Pos2) {
    p.circle_stroke(c, 6., (4., CASING));
    p.circle_stroke(c, 6., (2., MINT));
    p.circle_filled(c, 1.8, MINT);
}

fn boat_mark(p: &egui::Painter, c: Pos2) {
    let hull = |r: f32| {
        vec![
            c + egui::vec2(-r, -r * 0.5),
            c + egui::vec2(r, -r * 0.5),
            c + egui::vec2(r * 0.55, r * 0.6),
            c + egui::vec2(-r * 0.55, r * 0.6),
        ]
    };
    p.add(egui::Shape::convex_polygon(hull(8.), CASING, egui::Stroke::NONE));
    p.add(egui::Shape::convex_polygon(hull(6.), GOLD, egui::Stroke::NONE));
}

fn watching_mark(p: &egui::Painter, c: Pos2, r: f32) {
    p.circle_stroke(c, r, (4., CASING));
    p.circle_stroke(c, r, (2., GOLD));
}

fn legend(ui: &mut egui::Ui, closed: bool, footpaths: bool) {
    #[derive(Clone, Copy)]
    enum Key {
        Road,
        Track,
        Trail,
        Footpath,
        Ferry,
        Closed,
        Boat,
    }
    let mut rows = vec![
        (Key::Road, "Road"),
        (Key::Track, "Track"),
        (Key::Trail, "Trail"),
    ];
    if footpaths {
        rows.push((Key::Footpath, "Worn footpath"));
    }
    rows.push((Key::Ferry, "Ferry route"));
    if closed {
        rows.push((Key::Closed, "Ferry not sailing"));
    }
    rows.push((Key::Boat, "Ferry under way"));
    const ROW: f32 = 20.;
    const SAMPLE: f32 = 34.;
    let font = FontId::proportional(13.);
    let p = ui.painter();
    let galleys: Vec<_> = rows
        .iter()
        .map(|(_, text)| p.layout_no_wrap((*text).into(), font.clone(), theme::BRIGHT))
        .collect();
    let (frame, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), rows.len() as f32 * ROW + 14.), egui::Sense::hover());
    let p = ui.painter();
    for (n, ((key, _), galley)) in rows.iter().zip(galleys).enumerate() {
        let mid = frame.top() + 7. + ROW * (n as f32 + 0.5);
        let (a, b) = (pos2(frame.left() + 10., mid), pos2(frame.left() + 10. + SAMPLE, mid));
        let c = a.lerp(b, 0.5);
        let solid = |width: f32, ink: C| {
            p.line_segment([a, b], (width + 2.2, CASING));
            p.line_segment([a, b], (width, ink));
        };
        match key {
            Key::Road => solid(2.8, ROAD),
            Key::Track => solid(1.4, ROAD),
            Key::Trail => dashed(p, &[a, b], 5., 4., (1.8, TRAIL)),
            Key::Footpath => solid(3., DESIRE),
            Key::Ferry => dashed(p, &[a, b], 9., 6., (2.2, BLUE)),
            Key::Closed => dashed(p, &[a, b], 9., 6., (2.2, CLOSED)),
            Key::Boat => boat_mark(p, c),
        }
        p.galley(pos2(b.x + 10., mid - galley.size().y / 2.), galley, theme::BRIGHT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dense_labels_prefer_a_clear_line_to_their_marker() {
        let at = pos2(200., 200.);
        let taken = [
            egui::Rect::from_center_size(pos2(200., 172.), egui::vec2(60., 20.)),
            egui::Rect::from_center_size(pos2(200., 228.), egui::vec2(60., 20.)),
        ];
        let clip = egui::Rect::from_min_max(Pos2::ZERO, pos2(400., 400.));
        let rect = badge(at, egui::vec2(76., 24.), clip, &taken, 0).unwrap();
        assert!(!taken.iter().any(|r| r.intersects(rect)));
        assert!(!taken.iter().any(|r| r.intersects(egui::Rect::from_two_pos(at, rect.clamp(at)))));
    }

    #[test]
    fn a_road_click_lands_at_the_visible_distance_along_the_deck() {
        let road = [[0., 0., 0.], [8., 0., 4.], [8., 20., 4.]];
        let project = |p: Vec3| Some(pos2(p.x, p.z));
        assert_eq!(road_position(&road, &project, pos2(9., 10.)), Some(Vec3::new(8., 4., 10.)));
    }

    #[test]
    fn neighbouring_names_keep_separate_click_targets() {
        let ctx = egui::Context::default();
        let center = pos2(290., 190.);
        let targets: [Marker; 3] = [
            (Pin::Town(0), center, "Market".into(), None),
            (Pin::Place(1), center, "Cafe".into(), None),
            (Pin::Place(2), center + egui::vec2(2., 2.), "Pier".into(), None),
        ];
        let _ = ctx.run(Default::default(), |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            let mut taken: Vec<_> = targets.iter()
                .map(|(_, at, ..)| egui::Rect::from_center_size(*at, egui::vec2(18., 18.)))
                .collect();
            for (pin, at, name, _) in &targets {
                let size = if *pin == Pin::Town(0) { 17. } else { 14. };
                let text = painter.layout_no_wrap(name.clone(), FontId::proportional(size), MINT);
                let rect = badge(*at, text.size() + egui::vec2(16., 8.), painter.clip_rect(), &taken, targets.len()).unwrap();
                taken.push(rect);
                assert_eq!(draw_pins(&painter, &targets, Some(rect.center()), None), Some(*pin));
            }
        });
    }

    #[test]
    fn dashes_keep_their_rhythm_round_a_corner() {
        // 10 on, 10 off along an L of 15 + 15: the gap that starts on the
        // first leg ends on the second.
        let line = [pos2(0., 0.), pos2(15., 0.), pos2(15., 15.)];
        let d = dashes(&line, 10., 10.);
        let near = |dash: &[Pos2; 2], a: Pos2, b: Pos2| dash[0].distance(a) < 1e-3 && dash[1].distance(b) < 1e-3;
        assert_eq!(d.len(), 2);
        assert!(near(&d[0], pos2(0., 0.), pos2(10., 0.)), "{d:?}");
        assert!(near(&d[1], pos2(15., 5.), pos2(15., 15.)), "{d:?}");
        let drawn: f32 = d.iter().map(|[a, b]| a.distance(*b)).sum();
        assert!((drawn - 20.).abs() < 1e-3, "{drawn}");
        assert!(dashes(&[pos2(0., 0.)], 4., 4.).is_empty());
    }
}

const UNWORN: C = C::from_rgb(170, 190, 160);
const FAINT: C = C::from_rgb(214, 178, 112);
const DESIRE: C = C::from_rgb(196, 120, 60);
const CLOSED: C = C::from_rgb(255, 151, 129);

fn departure_status(d: &sim_core::Content, f: &bridge::Frame, id: usize) -> (C, String) {
    let room = &d.rooms[id];
    if f.ferry_launch.stopped() && id == f.ferry_launch.berth {
        return (CLOSED, "departures suspended · launch repair".into());
    }
    let limit = room
        .ferry
        .as_ref()
        .map_or(d.climate.wind_max, |service| service.max_wind_kmh);
    let wind = f.weather.wind_kmh;
    if wind > limit {
        return (
            CLOSED,
            format!("departures suspended · wind {wind} / {limit} km/h"),
        );
    }
    (BLUE, ferry_fog_status(d, f, id))
}

/// Interpolate on the road deck to land on the bridge, not the water below.
fn road_position(
    path: &[sim_core::Waypoint],
    project: &impl Fn(Vec3) -> Option<Pos2>,
    pt: Pos2,
) -> Option<Vec3> {
    path.windows(2).filter_map(|pair| {
        let a = crate::world(pair[0]);
        let b = crate::world(pair[1]);
        let start = project(a)?;
        let line = project(b)? - start;
        let t = ((pt - start).dot(line) / line.length_sq().max(f32::EPSILON)).clamp(0., 1.);
        Some((pt.distance(start + t * line), a.lerp(b, t)))
    })
    .min_by(|a, b| a.0.total_cmp(&b.0))
    .map(|(_, at)| at)
}

fn near_line(points: &[Pos2], pt: Pos2) -> f32 {
    points
        .windows(2)
        .map(|segment| {
            let [a, b] = [segment[0], segment[1]];
            let line = b - a;
            let t = ((pt - a).dot(line) / line.length_sq().max(f32::EPSILON)).clamp(0., 1.);
            pt.distance(a + t * line)
        })
        .fold(f32::INFINITY, f32::min)
}

pub(super) fn place_names(feed: &Feed) -> impl Iterator<Item = usize> + '_ {
    feed.data.rooms.iter().enumerate().filter_map(|(id, r)| {
        (matches!(
            r.key.as_str(),
            "reach-airstrip" | "reach-relay-yard" | "light-tower" | "bay-working-apron"
        ) || feed
            .view
            .salt_counter
            .is_some_and(|counter| counter.room == id))
        .then_some(id)
    })
}
