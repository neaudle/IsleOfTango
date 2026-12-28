//! The island map: settlements, places, paths and ferries, drawn through the
//! main Preview camera and clickable.
use super::*;
use crate::bridge::crossings;
use crate::navigation::{self, Destination, Source};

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
    let footpaths = v.span < FOOTPATH_SPAN;
    let mut highlighted = None;
    let mut landmark_jump = None;
    let section = |ui: &mut egui::Ui, title: &str| {
        ui.add_space(10.);
        ui.label(RichText::new(title).size(12.).color(theme::BRIGHT.gamma_multiply(0.6)));
        ui.add_space(2.);
    };
    egui::ScrollArea::vertical().show(ui, |ui| {
        if let Some((name, _)) = &subject {
            ui.colored_label(GOLD, format!("Gold ring · {name}"));
        }
        ui.weak("Click a name on the map or here to go there.");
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
        section(ui, "FERRIES");
        for &(id, room) in &ferries {
            let (tint, status) = departure_status(d, &feed.view, id);
            let trips = feed.fleet.live.values().filter(|s| s.id.service == id);
            ui.colored_label(
                tint,
                format!(
                    "{} ↔ {} ferry · {status}",
                    d.settlements[d.district(room.parent)].name,
                    d.settlements[d.district(id)].name
                ),
            );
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
        section(ui, "PLACES");
        ui.horizontal_wrapped(|ui| {
            for id in place_names(feed) {
                let row = ui.link(RichText::new(&d.rooms[id].name).color(GOLD));
                if row.hovered() {
                    highlighted = Some(Pin::Place(id));
                }
                if row.clicked() {
                    landing_jump = Some(id);
                }
            }
            for (id, mark) in d.landmarks.iter().enumerate() {
                let row = ui.link(&mark.name);
                if row.hovered() {
                    highlighted = Some(Pin::Landmark(id));
                }
                if row.clicked() {
                    landmark_jump = Some(id);
                }
            }
        });
        section(ui, "WILDLIFE");
        for &(habitat, visibility) in &feed.view.wildlife {
            let row = ui.link(format!("{} · {}", habitat.fauna.display_name(), visibility.caption()));
            if row.hovered() {
                highlighted = Some(Pin::Wild(habitat.room));
            }
            if row.clicked() {
                landing_jump = Some(habitat.room);
            }
        }
        section(ui, "KEY");
        let closed = ferries.iter().any(|(id, _)| departure_status(d, &feed.view, *id).0 == CLOSED);
        legend(ui, closed, footpaths);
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
    {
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
            dashed_plain(&p, &points, 2.5, 3.5, (1.6, TRAIL));
            if let Some(pt) = hover
                && near_line(&points, pt) < 5.
            {
                hover_text = Some((format!("Trail to {}", room.name), FAINT));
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
                p.add(egui::Shape::line(points.clone(), (road_width(*class) + 2., CASING)));
            }
        }
        for (class, points, r) in &roads {
            if points.len() < 2 {
                continue;
            }
            p.add(egui::Shape::line(points.clone(), (road_width(*class), road_ink(*class))));
            if let Some(pt) = hover
                && near_line(points, pt) < 5.
            {
                if clicked.is_some() {
                    road_hit = road_position(&r.points, &project, pt);
                }
                let kind = if *class == Class::Road { "Road" } else { "Track" };
                hover_text = Some((
                    format!("{kind} · {} to {} · {:.1} km", r.from, r.to, r.length_m / 1000.),
                    C::WHITE,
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
                    dashed_plain(&p, &points, 6., 6., (1., UNWORN));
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

    {
        for &(id, room) in &ferries {
            let lane = ferry::lane(d, &feed.fleet.piers, id);
            let points: Vec<Pos2> = lane
                .points()
                .iter()
                .filter_map(|&[x, y, z]| project(crate::world([x, y, z])))
                .collect();
            let (tint, status) = departure_status(d, &feed.view, id);

            let ink = if tint == CLOSED { CLOSED_INK } else { SEA_INK };
            dashed_plain(&p, &points, 7., 5., (1.8, ink));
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
    // Buildings as a printed map shows them: small dark blocks, from where a
    // town is more than a dot until the real roofs take over.
    let sheet = crate::turf::sheet(true, v.span);
    if sheet > 0. && v.span < 16000. {
        let ink = BUILT.gamma_multiply(sheet.min(1.));
        for (id, room) in d.rooms.iter().enumerate() {
            if room.outdoor || room.z != 0. {
                continue;
            }
            let at = center(room);
            let turn = facing(d, id);
            let (w, l) = (room.width as f32 / 2., room.depth as f32 / 2.);
            let corners: Vec<Pos2> = [(-1., -1.), (-1., 1.), (1., 1.), (1., -1.)]
                .into_iter()
                .filter_map(|(x, z)| project(at + turn * Vec3::new(x * w, 0., z * l)))
                .collect();
            if corners.len() == 4 && corners.iter().any(|c| map_rect.contains(*c)) {
                p.add(egui::Shape::convex_polygon(corners, ink, (0.8, ink)));
            }
        }
    }
    // Most important first: a name that cannot be fitted is left to its mark.
    // Pointing at a town says what is happening there right now.
    let live = scenes(feed);
    for (id, town) in d.settlements.iter().enumerate() {
        if let Some(at) = project(center(&d.rooms[d.center(id)])) {
            let now = live[id].map(|i| invitation(feed, i));
            pins.push((Pin::Town(id), at, town.name.clone(), now));
        }
    }
    for id in place_names(feed) {
        let r = &d.rooms[id];
        if let Some(at) = xy(r.x, r.y) {
            pins.push((Pin::Place(id), at, r.name.clone(), None));
        }
    }
    for (id, mark) in d.landmarks.iter().enumerate() {
        if let Some(at) = xy(mark.x, mark.y) {
            pins.push((Pin::Landmark(id), at, mark.name.clone(), None));
        }
    }
    for &(habitat, visibility) in &feed.view.wildlife {
        let [x, y, _] = habitat.center;
        if let Some(at) = xy(x, y) {
            pins.push((
                Pin::Wild(habitat.room),
                at,
                habitat.fauna.display_name().to_string(),
                Some(visibility.caption().to_string()),
            ));
        }
    }
    furniture(&p, map_rect, v, &project);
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
/// The sheet's inks: every line and name on the map is drawn in one of these,
/// with the paper showing round it, as on a printed map.
const CASING: C = C::from_rgb(54, 38, 30);
const PAPER: C = C::from_rgb(246, 240, 220);
const INK: C = C::from_rgb(36, 30, 28);
const ROAD: C = C::from_rgb(238, 126, 66);
const TRACK: C = C::from_rgb(252, 244, 222);
const TRAIL: C = C::from_rgb(96, 58, 36);
const SEA_INK: C = C::from_rgb(22, 74, 130);
const CLOSED_INK: C = C::from_rgb(176, 40, 30);
const WILD_INK: C = C::from_rgb(16, 88, 66);
const PLACE_INK: C = C::from_rgb(112, 52, 18);
const BUILT: C = C::from_rgb(84, 62, 56);

fn road_width(class: sim_core::geography::network::Class) -> f32 {
    if class == sim_core::geography::network::Class::Road { 2.8 } else { 1.2 }
}

fn road_ink(class: sim_core::geography::network::Class) -> C {
    if class == sim_core::geography::network::Class::Road { ROAD } else { TRACK }
}

/// A name written straight onto the sheet: the paper shows round each letter
/// so it stays readable across contours, roads and the coast.
fn inked(p: &egui::Painter, at: Pos2, text: &std::sync::Arc<egui::Galley>, ink: C, paper: C) {
    for k in 0..12 {
        let a = k as f32 * std::f32::consts::TAU / 12.;
        p.galley_with_override_text_color(at + 1.5 * egui::vec2(a.cos(), a.sin()), text.clone(), paper);
    }
    p.galley_with_override_text_color(at, text.clone(), ink);
}

fn lettering(p: &egui::Painter, text: &str, size: f32, italics: bool, spacing: f32) -> std::sync::Arc<egui::Galley> {
    let mut format = egui::TextFormat::simple(FontId::proportional(size), INK);
    format.italics = italics;
    format.extra_letter_spacing = spacing;
    let mut job = egui::text::LayoutJob::default();
    job.append(text, 0., format);
    p.layout_job(job)
}

/// The longest round distance (1, 2 or 5 times a power of ten metres) that
/// fits in `room` points at `per_m` points a metre.
fn scale_length(per_m: f32, room: f32) -> f32 {
    let most = room / per_m.max(1e-6);
    let decade = 10_f32.powf(most.log10().floor());
    [5., 2., 1.].into_iter().map(|k| k * decade).find(|m| *m <= most).unwrap_or(decade)
}

/// What a sheet carries besides the land: its title, a north point and a
/// scale bar that keeps to round distances as the map is zoomed.
fn furniture(p: &egui::Painter, frame: egui::Rect, v: &View, project: &impl Fn(Vec3) -> Option<Pos2>) {
    let title = lettering(p, "ISLE OF TANGO", 15., false, 4.);
    let at = frame.left_top() + egui::vec2(26., 18.);
    inked(p, at, &title, INK, PAPER);
    let rule = at.y + title.size().y + 3.;
    let end = at.x + title.size().x - 4.;
    p.line_segment([pos2(at.x, rule), pos2(end, rule)], (1.2, INK));
    p.line_segment([pos2(at.x, rule + 3.), pos2(end, rule + 3.)], (0.6, INK));

    let here = v.focus.with_y(0.);
    let (Some(a), Some(b)) = (project(here), project(here + Vec3::X * 100.)) else { return };
    let per_m = a.distance(b) / 100.;
    if !per_m.is_finite() || per_m <= 0. {
        return;
    }
    let metres = scale_length(per_m, 150.);
    let half = metres * per_m / 2.;
    let left = pos2(frame.left() + 26., frame.bottom() - 26.);
    let bar = |x0: f32, x1: f32, fill: C| {
        let r = egui::Rect::from_min_max(pos2(left.x + x0, left.y - 5.), pos2(left.x + x1, left.y));
        p.rect_filled(r.expand(1.), 0., INK);
        p.rect_filled(r, 0., fill);
    };
    bar(0., half, INK);
    bar(half, 2. * half, PAPER);
    let text = if metres >= 1000. { format!("{} km", metres / 1000.) } else { format!("{metres} m") };
    let name = lettering(p, &text, 12., false, 0.);
    inked(p, pos2(left.x + 2. * half + 7., left.y - 3. - name.size().y / 2.), &name, INK, PAPER);
    // The map is always square to the island: north is up the sheet.
    let north = pos2(left.x + 8., left.y - 30.);
    let arrow = vec![
        north + egui::vec2(0., -14.),
        north + egui::vec2(6., 6.),
        north + egui::vec2(0., 2.),
        north + egui::vec2(-6., 6.),
    ];
    p.add(egui::Shape::closed_line(arrow.clone(), (3.4, PAPER)));
    p.add(egui::Shape::convex_polygon(vec![arrow[0], arrow[1], arrow[2]], INK, egui::Stroke::NONE));
    p.add(egui::Shape::closed_line(arrow, (1.1, INK)));
    let n = lettering(p, "N", 11., false, 0.);
    inked(p, north + egui::vec2(-n.size().x / 2., -31.), &n, INK, PAPER);
}

/// A broken line with no casing, for the thin dotted and dashed lines of
/// trails and ferry routes.
fn dashed_plain(p: &egui::Painter, points: &[Pos2], on: f64, off: f64, stroke: impl Into<egui::Stroke>) {
    let stroke = stroke.into();
    for [a, b] in dashes(points, on, off, p.clip_rect().expand(stroke.width)) {
        p.line_segment([a, b], stroke);
    }
}

/// The drawn stretches of a broken line along `points`: `on` points drawn,
/// `off` points skipped, carried round the corners so the rhythm stays even.
fn dashes(points: &[Pos2], on: f64, off: f64, clip: egui::Rect) -> Vec<[Pos2; 2]> {
    let mut out = Vec::new();
    let period = on + off;
    let mut phase = 0.;
    for pair in points.windows(2) {
        // Near the camera a ferry lane can project millions of pixels
        // beyond the screen. Walk only the visible interval, in pixels
        // from the original start so panning doesn't move the pattern.
        let a = pair[0];
        let dx = pair[1].x as f64 - a.x as f64;
        let dy = pair[1].y as f64 - a.y as f64;
        let len = dx.hypot(dy);
        if !len.is_finite() || len == 0. {
            continue;
        }
        let mut start = 0_f64;
        let mut end = len;
        for (origin, dir, lo, hi) in [
            (a.x, dx / len, clip.left(), clip.right()),
            (a.y, dy / len, clip.top(), clip.bottom()),
        ] {
            if dir == 0. {
                if origin < lo || origin > hi {
                    end = 0.;
                }
            } else {
                let t0 = (lo as f64 - origin as f64) / dir;
                let t1 = (hi as f64 - origin as f64) / dir;
                start = start.max(t0.min(t1));
                end = end.min(t0.max(t1));
            }
        }
        if start < end {
            let at = |t: f64| pos2(
                (a.x as f64 + dx * (t / len)) as f32,
                (a.y as f64 + dy * (t / len)) as f32,
            );
            let first = start - (start + phase).rem_euclid(period);
            let count = ((end - first) / period).ceil() as usize;
            for i in 0..count {
                let t = first + i as f64 * period;
                if t + on > start {
                    out.push([at(t.max(start)), at((t + on).min(end))]);
                }
            }
        }
        phase = (phase + len) % period;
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

type Marker = (Pin, Pos2, String, Option<String>);

/// Reserve the dots before laying out any text. For a group of neighbours
/// fan the names out in rows, joining each to its own location.
fn badge(at: Pos2, size: egui::Vec2, clip: egui::Rect, taken: &[egui::Rect], dots: usize) -> Option<egui::Rect> {
    let dx = size.x * 0.5 + 11.;
    let dy = size.y * 0.5 + 11.;
    let mut fallback = None;
    for row in 0..5 {
        let y = dy + row as f32 * (size.y + 5.);
        let side = y - dy;
        for (x, y) in [
            (dx, side), (-dx, side), (0., -y), (0., y), (dx, -side), (-dx, -side),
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

/// How a kind of name is lettered: towns large and spaced, places in brown,
/// natural features and wildlife in italics, as a printed map tells them apart.
fn name_galley(p: &egui::Painter, pin: Pin, name: &str) -> (std::sync::Arc<egui::Galley>, C) {
    let (ink, size, italics, spacing) = match pin {
        Pin::Town(_) => (INK, 17., false, 0.8),
        Pin::Place(_) => (PLACE_INK, 13., false, 0.),
        Pin::Landmark(_) => (INK, 12.5, true, 0.),
        Pin::Wild(_) => (WILD_INK, 12.5, true, 0.),
    };
    (lettering(p, name, size, italics, spacing), ink)
}

/// Room kept round a name so its paper edge never touches a neighbour's.
const NAME_PAD: egui::Vec2 = egui::vec2(8., 4.);

fn draw_pins(
    p: &egui::Painter,
    pins: &[Marker],
    hover: Option<Pos2>,
    highlighted: Option<Pin>,
) -> Option<Pin> {
    let clip = p.clip_rect().shrink(3.);
    let mut taken: Vec<_> = pins.iter().map(|(_, at, ..)| egui::Rect::from_center_size(*at, egui::vec2(14., 14.))).collect();
    let mut hit = hover.and_then(|pt| pins.iter().enumerate()
        .filter(|(_, (_, at, ..))| at.distance(pt) <= 10.)
        .min_by(|(_, a), (_, b)| a.1.distance(pt).total_cmp(&b.1.distance(pt)))
        .map(|(i, _)| i));
    let mut labels = Vec::new();
    for (i, (pin, at, name, _)) in pins.iter().enumerate() {
        if !clip.contains(*at) {
            continue;
        }
        let (text, ink) = name_galley(p, *pin, name);
        if let Some(rect) = badge(*at, text.size() + NAME_PAD, clip, &taken, pins.len()) {
            // A name beside its mark needs no line; one pushed away gets a
            // hairline if it is a town or a place of work. A hill or a
            // colony that has no room for its name keeps only its mark,
            // and says what it is when pointed at.
            let edge = rect.clamp(*at);
            let far = edge.distance(*at) > 18.;
            let adrift = edge.distance(*at) > 60. && !matches!(pin, Pin::Town(_));
            if adrift || far && matches!(pin, Pin::Landmark(_) | Pin::Wild(_)) {
                continue;
            }
            taken.push(rect);
            if hover.is_some_and(|pt| rect.contains(pt)) {
                hit = Some(i);
            }
            if far {
                p.line_segment([*at, edge], (2.6, PAPER));
                p.line_segment([*at, edge], (0.9, ink));
            }
            labels.push((i, rect, text, ink));
        }
    }
    let active = |i: usize| hit == Some(i) || highlighted == Some(pins[i].0);
    for (i, (pin, at, ..)) in pins.iter().enumerate() {
        if active(i) {
            p.circle_filled(*at, 11., GOLD);
            p.circle_stroke(*at, 11., (1.2, INK));
        }
        match pin {
            Pin::Town(_) => map_labels::town_mark(p, *at),
            Pin::Place(_) => place_mark(p, *at),
            Pin::Landmark(_) => landmark_mark(p, *at),
            Pin::Wild(_) => wildlife_mark(p, *at),
        }
    }
    for (i, rect, text, ink) in &labels {
        let at = rect.center() - text.size() * 0.5;
        if active(*i) {
            p.rect_filled(rect.shrink2(egui::vec2(1., 0.)), 4., GOLD);
            p.galley_with_override_text_color(at, text.clone(), INK);
        } else {
            inked(p, at, text, *ink, PAPER);
            // Towns are set heavier than anything else on the sheet.
            if matches!(pins[*i].0, Pin::Town(_)) {
                p.galley_with_override_text_color(at + egui::vec2(0.6, 0.), text.clone(), *ink);
            }
        }
    }
    if let (Some(i), Some(pt)) = (hit, hover) {
        let (_, _, name, detail) = &pins[i];
        if detail.is_some() || !labels.iter().any(|(j, ..)| *j == i) {
            let caption = detail.as_ref().map_or_else(|| name.clone(), |s| format!("{name} · {s}"));
            label(p, pt - egui::vec2(0., 24.), &caption, C::WHITE);
        }
    }
    hit.map(|i| pins[i].0)
}

fn place_mark(p: &egui::Painter, c: Pos2) {
    let square = egui::Rect::from_center_size(c, egui::vec2(6., 6.));
    p.rect_filled(square.expand(1.6), 1., PAPER);
    p.rect_filled(square, 0., PLACE_INK);
}

/// A natural feature: the small solid triangle of a summit or viewpoint.
fn landmark_mark(p: &egui::Painter, c: Pos2) {
    let peak = |r: f32| {
        vec![c + egui::vec2(0., -r), c + egui::vec2(r * 0.95, r * 0.7), c + egui::vec2(-r * 0.95, r * 0.7)]
    };
    p.add(egui::Shape::convex_polygon(peak(6.2), PAPER, egui::Stroke::NONE));
    p.add(egui::Shape::convex_polygon(peak(4.2), INK, egui::Stroke::NONE));
}

fn wildlife_mark(p: &egui::Painter, c: Pos2) {
    p.circle_filled(c, 6.4, PAPER);
    p.circle_stroke(c, 4.6, (1.4, WILD_INK));
    p.circle_filled(c, 1.6, WILD_INK);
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
    p.add(egui::Shape::convex_polygon(hull(8.), PAPER, egui::Stroke::NONE));
    p.add(egui::Shape::convex_polygon(hull(6.), SEA_INK, egui::Stroke::NONE));
}

fn watching_mark(p: &egui::Painter, c: Pos2, r: f32) {
    p.circle_stroke(c, r, (4.5, INK));
    p.circle_stroke(c, r, (2.5, GOLD));
}

/// The key: each sample is drawn on a slip of the sheet's own paper, in the
/// inks the map uses.
fn legend(ui: &mut egui::Ui, closed: bool, footpaths: bool) {
    #[derive(Clone, Copy)]
    enum Key {
        Town,
        Place,
        Landmark,
        Wild,
        Road,
        Track,
        Trail,
        Footpath,
        Ferry,
        Closed,
        Boat,
        Contour,
    }
    let mut rows = vec![
        (Key::Town, "Town"),
        (Key::Place, "Place of work"),
        (Key::Landmark, "Landmark"),
        (Key::Wild, "Wildlife"),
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
    rows.push((Key::Contour, "Contours, 20 m and 100 m"));
    const ROW: f32 = 22.;
    const SAMPLE: f32 = 34.;
    const LAND: C = C::from_rgb(222, 214, 170);
    const SEA: C = C::from_rgb(176, 208, 220);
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
        let slip = egui::Rect::from_min_max(a, b).expand2(egui::vec2(6., 8.));
        let water = matches!(key, Key::Ferry | Key::Closed | Key::Boat);
        p.rect_filled(slip, 2., if water { SEA } else { LAND });
        let solid = |width: f32, ink: C| {
            p.line_segment([a, b], (width + 2., CASING));
            p.line_segment([a, b], (width, ink));
        };
        match key {
            Key::Town => map_labels::town_mark(p, c),
            Key::Place => place_mark(p, c),
            Key::Landmark => landmark_mark(p, c),
            Key::Wild => wildlife_mark(p, c),
            Key::Road => solid(2.8, ROAD),
            Key::Track => solid(1.2, TRACK),
            Key::Trail => dashed_plain(p, &[a, b], 2.5, 3.5, (1.6, TRAIL)),
            Key::Footpath => solid(3., DESIRE),
            Key::Ferry => dashed_plain(p, &[a, b], 7., 5., (1.8, SEA_INK)),
            Key::Closed => dashed_plain(p, &[a, b], 7., 5., (1.8, CLOSED_INK)),
            Key::Boat => boat_mark(p, c),
            Key::Contour => {
                let brown = C::from_rgb(150, 110, 70);
                p.line_segment([a + egui::vec2(0., -3.), b + egui::vec2(0., -3.)], (0.8, brown));
                p.line_segment([a + egui::vec2(0., 3.), b + egui::vec2(0., 3.)], (1.6, brown));
            }
        }
        p.galley(pos2(b.x + 14., mid - galley.size().y / 2.), galley, theme::BRIGHT);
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
    fn the_scale_bar_keeps_to_round_distances() {
        // 150 points of room: the whole island, a district, a town.
        assert_eq!(scale_length(0.0232, 150.), 5000.);
        assert_eq!(scale_length(0.1125, 150.), 1000.);
        assert_eq!(scale_length(0.9, 150.), 100.);
        assert_eq!(scale_length(4.0, 150.), 20.);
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
                .map(|(_, at, ..)| egui::Rect::from_center_size(*at, egui::vec2(14., 14.)))
                .collect();
            for (pin, at, name, _) in &targets {
                let (text, _) = name_galley(&painter, *pin, name);
                let rect = badge(*at, text.size() + NAME_PAD, painter.clip_rect().shrink(3.), &taken, targets.len()).unwrap();
                taken.push(rect);
                assert_eq!(draw_pins(&painter, &targets, Some(rect.center()), None), Some(*pin));
            }
        });
    }

    #[test]
    fn zoomed_routes_skip_offscreen_miles_without_restarting_the_pattern() {
        let clip = egui::Rect::from_min_max(pos2(1., 0.), pos2(30., 10.));
        let line = [pos2(-100_000_000., 5.), pos2(100_000_000., 5.)];
        assert_eq!(dashes(&line, 10., 10., clip), [
            [pos2(1., 5.), pos2(10., 5.)],
            [pos2(20., 5.), pos2(30., 5.)],
        ]);
        let line = [pos2(40., -15.), pos2(40., 5.), pos2(0., 5.)];
        assert_eq!(dashes(&line, 10., 10., clip), [[pos2(20., 5.), pos2(10., 5.)]]);
    }

    #[test]
    fn dashes_keep_their_rhythm_round_a_corner() {
        // 10 on, 10 off along an L of 15 + 15: the gap that starts on the
        // first leg ends on the second.
        let line = [pos2(0., 0.), pos2(15., 0.), pos2(15., 15.)];
        let d = dashes(&line, 10., 10., egui::Rect::EVERYTHING);
        let near = |dash: &[Pos2; 2], a: Pos2, b: Pos2| dash[0].distance(a) < 1e-3 && dash[1].distance(b) < 1e-3;
        assert_eq!(d.len(), 2);
        assert!(near(&d[0], pos2(0., 0.), pos2(10., 0.)), "{d:?}");
        assert!(near(&d[1], pos2(15., 5.), pos2(15., 15.)), "{d:?}");
        let drawn: f32 = d.iter().map(|[a, b]| a.distance(*b)).sum();
        assert!((drawn - 20.).abs() < 1e-3, "{drawn}");
        assert!(dashes(&[pos2(0., 0.)], 4., 4., egui::Rect::EVERYTHING).is_empty());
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
