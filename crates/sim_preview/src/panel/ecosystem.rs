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
        ui.weak("Click a settlement, a place, a path or a ferry on the island.");
        ui.horizontal_wrapped(|ui| {
            for (id, town) in d.settlements.iter().enumerate() {
                if ui.link(&town.name).clicked() {
                    town_jump = Some(id);
                }
            }
            for id in place_names(feed) {
                if ui.link(&d.rooms[id].name).clicked() {
                    landing_jump = Some(id);
                }
            }
        });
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
    {
        for (id, room) in d
            .rooms
            .iter()
            .enumerate()
            .filter(|(_, r)| matches!(r.portal, sim_core::Portal::Trail))
        {
            if room.trail.is_empty() {
                continue;
            }
            route(
                id,
                room.trail
                    .iter()
                    .filter_map(|&[x, y, z]| project(crate::world([x, y, z])))
                    .collect(),
                egui::Stroke::new(1.5_f32, TRAIL),
            );
        }
        // Open ground is drawn from the tread walkers have left on it, so an
        // unused or barred line stays a dashed ghost while a chosen one
        // thickens into a path over the days.
        for c in 0..d.crossings().len() {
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

    {
        for &(id, _) in &ferries {
            let lane = ferry::lane(d, &feed.fleet.piers, id);
            let points = lane
                .points()
                .iter()
                .filter_map(|&[x, y, z]| project(crate::world([x, y, z])))
                .collect();
            let (tint, _) = departure_status(d, &feed.view, id);
            route(
                id,
                points,
                egui::Stroke::new(if tint == CLOSED { 3_f32 } else { 2_f32 }, tint),
            );
        }
        for sailing in feed.fleet.live.values() {
            let at = sailing.hull.translation;
            let Some(c) = project(at) else { continue };
            p.circle_filled(c, 5., GOLD);
            p.circle_stroke(c, 5., (1., C::from_gray(30)));
            if !sailing.riders.is_empty() && clicked.is_some_and(|pt| pt.distance(c) <= 7.) {
                boat = Some(sailing);
            }
        }
        if let Some((pilot, ferry)) = feed.view.bay_gangway_survey
            && let Some(c) = project(location(feed, pilot))
            && let Some(a) = project(center(&d.rooms[feed.view.poses[pilot].room]))
            && let Some(b) = project(center(&d.rooms[ferry]))
        {
            for dash in 0..24 {
                let t = dash as f32 / 24.;
                p.line_segment([a.lerp(b, t), a.lerp(b, t + 0.025)], (1.5, AIR));
            }
            p.circle_filled(c, 5., AIR);
            if clicked.is_some_and(|pt| pt.distance(c) <= 7. || near_line(&[a, b], pt) <= 5.) {
                follow_resident = Some(pilot);
            }
        }
    }
    {
        for (mark, site) in d.landmarks.iter().zip(d.landmark_sites()) {
            let Some(c) = xy(mark.x, mark.y) else {
                continue;
            };
            p.circle_filled(c, if site.resources > 0 { 3. } else { 1.5 }, C::WHITE);
            if hover.is_some_and(|pt| pt.distance(c) < 7.) {
                label(&p, c - egui::vec2(0., 13.), &mark.name, C::WHITE);
            }
        }
        for &(habitat, visibility) in &feed.view.wildlife {
            let [x, y, _] = habitat.center;
            let Some(c) = xy(x, y) else { continue };
            place_targets.push((habitat.room, c));
            p.circle_stroke(c, 5., (2., MINT));
            if hover.is_some_and(|pt| pt.distance(c) < 10.) {
                label(&p, c - egui::vec2(0., 13.), visibility.caption(), MINT);
            }
        }
    }
    let mut map_labels = map_labels::Labels::default();
    {
        for id in place_names(feed) {
            let room = &d.rooms[id];
            let Some(c) = xy(room.x, room.y) else {
                continue;
            };
            place_targets.push((id, c));
            p.rect_filled(
                egui::Rect::from_center_size(c, egui::vec2(6., 6.)),
                1.,
                GOLD,
            );
            if hover.is_some_and(|pt| pt.distance(c) < 8.) {
                label(&p, c - egui::vec2(0., 13.), &room.name, GOLD);
            }
        }
        town_jump = town_jump.or(map_labels::settlements(
            &p,
            feed,
            &project,
            clicked,
            &mut map_labels,
        ));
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
        p.circle_stroke(c, 11., (2., GOLD));
    }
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

const TRAIL: C = C::from_rgb(245, 221, 160);
const UNWORN: C = C::from_rgb(170, 190, 160);
const FAINT: C = C::from_rgb(214, 178, 112);
const DESIRE: C = C::from_rgb(196, 120, 60);
const AIR: C = C::from_rgb(218, 184, 255);
const CLOSED: C = C::from_rgb(255, 151, 129);

fn departure_status(d: &sim_core::Content, f: &bridge::Frame, id: usize) -> (C, String) {
    let room = &d.rooms[id];
    if f.ferry_launch.stopped() && id == f.ferry_launch.berth {
        return (CLOSED, "departures suspended · launch repair".into());
    }
    if room.key == "bay-ferry" && f.bay_gangway_sound == Some(false) {
        return (CLOSED, "departures suspended · broken gangway".into());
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
