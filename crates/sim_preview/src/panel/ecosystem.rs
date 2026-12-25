//! The island map: settlements, places, paths and ferries, drawn through the
//! main Preview camera and clickable.
use super::*;
use crate::bridge::crossings;
use crate::navigation::{self, Destination, Source};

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
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.weak("Click a name here, or anything on the map, to go there.");
        ui.add_space(6.);
        ui.label(RichText::new("Settlements").color(theme::BRIGHT));
        for (id, town) in d.settlements.iter().enumerate() {
            if ui.link(&town.name).clicked() {
                town_jump = Some(id);
            }
        }
        ui.add_space(6.);
        ui.label(RichText::new("Places").color(theme::BRIGHT));
        for id in place_names(feed) {
            if ui.link(&d.rooms[id].name).clicked() {
                landing_jump = Some(id);
            }
        }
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
    let mut place_targets = Vec::new();
    let footpaths = v.span < FOOTPATH_SPAN;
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

    let mut any_closed = false;
    {
        for &(id, _) in &ferries {
            let lane = ferry::lane(d, &feed.fleet.piers, id);
            let points: Vec<Pos2> = lane
                .points()
                .iter()
                .filter_map(|&[x, y, z]| project(crate::world([x, y, z])))
                .collect();
            let (tint, status) = departure_status(d, &feed.view, id);
            any_closed |= tint == CLOSED;
            dashed(&p, &points, 9., 6., (2.2, tint));
            if let Some(pt) = hover
                && near_line(&points, pt) < 5.
            {
                hover_text = Some((format!("Ferry · {status}"), tint));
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
    {
        for mark in &d.landmarks {
            let Some(c) = xy(mark.x, mark.y) else {
                continue;
            };
            landmark_mark(&p, c);
            if hover.is_some_and(|pt| pt.distance(c) < 7.) {
                hover_text = Some((mark.name.clone(), C::WHITE));
            }
        }
        for &(habitat, visibility) in &feed.view.wildlife {
            let [x, y, _] = habitat.center;
            let Some(c) = xy(x, y) else { continue };
            place_targets.push((habitat.room, c));
            wildlife_mark(&p, c);
            if hover.is_some_and(|pt| pt.distance(c) < 10.) {
                hover_text = Some((
                    format!("{} · {}", habitat.fauna.display_name(), visibility.caption()),
                    MINT,
                ));
            }
        }
    }
    let mut map_labels = map_labels::Labels::default();
    {
        // Settlement names first: they are never the ones left out.
        town_jump = town_jump.or(map_labels::settlements(
            &p,
            feed,
            &project,
            clicked,
            &mut map_labels,
            true,
        ));
        for id in place_names(feed) {
            let room = &d.rooms[id];
            let Some(c) = xy(room.x, room.y) else {
                continue;
            };
            place_targets.push((id, c));
            place_mark(&p, c);
            // Named where there is room, otherwise when pointed at.
            if map_labels.draw(&p, c + egui::vec2(0., 15.), &room.name, GOLD).is_none()
                && hover.is_some_and(|pt| pt.distance(c) < 8.)
            {
                hover_text = Some((room.name.clone(), GOLD));
            }
        }
    }
    if let Some(pt) = clicked
        && boat.is_none()
        && follow_resident.is_none()
    {
        landing_jump = place_targets
            .iter()
            .filter(|(_, pos)| pt.distance(*pos) <= 7.)
            .min_by(|(_, a), (_, b)| pt.distance(*a).total_cmp(&pt.distance(*b)))
            .map(|&(id, _)| id);
        if landing_jump.is_none() {
            landing_jump = route_hit.filter(|_| town_jump.is_none());
        }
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
    legend(&p, map_rect, any_closed, footpaths, subject.is_some());
    let handled = town_jump.is_some()
        || landing_jump.is_some()
        || boat.is_some()
        || follow_resident.is_some();
    if let Some(town) = town_jump {
        navigation::jump(v, watch, |v, _| {
            frame_settlement(v, feed, arrivals, town);
            v.ferry = None;
            v.room = None;
            v.peek = None;
            v.peek_ferry = None;
            v.inspect = false;
            v.atlas = false;
        });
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
            Source::Chart,
        );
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

/// The key to the map: one row for each kind of mark that can be on it now.
fn legend(p: &egui::Painter, map: egui::Rect, closed: bool, footpaths: bool, watching: bool) {
    #[derive(Clone, Copy)]
    enum Key {
        Town,
        Place,
        Landmark,
        Wildlife,
        Road,
        Track,
        Trail,
        Footpath,
        Ferry,
        Closed,
        Boat,
        Watching,
    }
    let mut rows = vec![
        (Key::Town, "Settlement"),
        (Key::Place, "Place to visit"),
        (Key::Landmark, "Landmark"),
        (Key::Wildlife, "Wildlife"),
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
    if watching {
        rows.push((Key::Watching, "What you are watching"));
    }
    const ROW: f32 = 20.;
    const SAMPLE: f32 = 34.;
    let font = FontId::proportional(13.);
    let galleys: Vec<_> = rows
        .iter()
        .map(|(_, text)| p.layout_no_wrap((*text).into(), font.clone(), theme::BRIGHT))
        .collect();
    let width = galleys.iter().map(|g| g.size().x).fold(0., f32::max) + SAMPLE + 30.;
    let frame = egui::Rect::from_min_size(
        map.left_top() + egui::vec2(12., 12.),
        egui::vec2(width, rows.len() as f32 * ROW + 14.),
    );
    if !map.contains_rect(frame) {
        return;
    }
    p.rect_filled(frame, 6., theme::PANEL.gamma_multiply(0.92));
    for (n, ((key, _), galley)) in rows.iter().zip(galleys).enumerate() {
        let mid = frame.top() + 7. + ROW * (n as f32 + 0.5);
        let (a, b) = (pos2(frame.left() + 10., mid), pos2(frame.left() + 10. + SAMPLE, mid));
        let c = a.lerp(b, 0.5);
        let solid = |width: f32, ink: C| {
            p.line_segment([a, b], (width + 2.2, CASING));
            p.line_segment([a, b], (width, ink));
        };
        match key {
            Key::Town => map_labels::town_mark(p, c),
            Key::Place => place_mark(p, c),
            Key::Landmark => landmark_mark(p, c),
            Key::Wildlife => wildlife_mark(p, c),
            Key::Road => solid(2.8, ROAD),
            Key::Track => solid(1.4, ROAD),
            Key::Trail => dashed(p, &[a, b], 5., 4., (1.8, TRAIL)),
            Key::Footpath => solid(3., DESIRE),
            Key::Ferry => dashed(p, &[a, b], 9., 6., (2.2, BLUE)),
            Key::Closed => dashed(p, &[a, b], 9., 6., (2.2, CLOSED)),
            Key::Boat => boat_mark(p, c),
            Key::Watching => watching_mark(p, c, 7.),
        }
        p.galley(pos2(b.x + 10., mid - galley.size().y / 2.), galley, theme::BRIGHT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
