//! Live island readings and overlays projected through the main Preview camera.
use super::*;
use crate::bridge::crossings;
use crate::navigation::{self, Destination, Source};

pub(super) fn window(
    ctx: &egui::Context,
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
    let mut story_jump = None;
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
    let layers_key = egui::Id::new("island chart layers");
    let mut layers = ctx
        .data(|data| data.get_temp::<Layers>(layers_key))
        .unwrap_or_default();
    let blue = C::from_rgb(97, 208, 235);
    let feeders = reach_feeders(d, &feed.view);
    let ferries: Vec<_> = d
        .rooms
        .iter()
        .enumerate()
        .filter(|(id, room)| {
            matches!(room.portal, sim_core::Portal::Ferry)
                && d.district(room.parent) != d.district(*id)
        })
        .collect();
    egui::Window::new("Island overview")
        .anchor(egui::Align2::RIGHT_TOP, [-10., 65.])
        .default_width(280.)
        .max_width(330.)
        .resizable(false)
        .vscroll(true)
        .max_height((ctx.content_rect().height() - 100.).max(180.))
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut layers.places, "Places");
                ui.checkbox(&mut layers.trails, "Land trails");
                ui.checkbox(&mut layers.transit, "Ferry & air");
                ui.checkbox(&mut layers.ecology, "Ecology & weather");
                ui.checkbox(&mut layers.power, "Reach power");
            });
            ui.horizontal_wrapped(|ui| {
                if let Some((name, _)) = &subject {
                    ui.colored_label(GOLD, format!("○ {name}"));
                }
                if layers.places {
                    ui.colored_label(MINT, "● Settlement");
                    ui.colored_label(GOLD, "■ Building");
                }
                if layers.trails {
                    ui.colored_label(TRAIL, "Land trail");
                    if !d.crossings().is_empty() {
                        ui.colored_label(UNWORN, "┄ Unworn open ground");
                        ui.colored_label(FAINT, "Faint path");
                        ui.colored_label(DESIRE, "Desire path");
                    }
                }
                if layers.transit {
                    ui.colored_label(BLUE, "Ferry lane");
                    ui.colored_label(CLOSED, "Suspended departures");
                    ui.colored_label(GOLD, "● Live ferry");
                    ui.colored_label(AIR, "– – Active survey flight");
                }
                if layers.ecology {
                    ui.colored_label(blue, "Streams & pools");
                    ui.colored_label(MINT, "○ Wildlife habitat");
                    ui.label("• Landmark");
                }
            });
            if layers.transit {
                for &(id, room) in &ferries {
                    let (tint, status) = departure_status(d, &feed.view, id);
                    let trips = feed.fleet.live.values().filter(|s| s.id.service == id);
                    let aboard: usize = trips.clone().map(|s| s.riders.len()).sum();
                    ui.colored_label(
                        tint,
                        format!(
                            "{} ↔ {} · {status} · {aboard} crossing now",
                            d.settlements[d.district(room.parent)].name,
                            d.settlements[d.district(id)].name
                        ),
                    );
                    ui.horizontal_wrapped(|ui| {
                        for endpoint in [room.parent, id] {
                            let town = &d.settlements[d.district(endpoint)].name;
                            if ui.link(format!("{town} landing")).clicked() {
                                landing_jump = Some(endpoint);
                            }
                        }
                    });
                    observations::ferry(ui, feed, id, aboard);
                    if room.key == "bay-ferry" {
                        ferry_service(ui, feed, id);
                        story_jump = crossing_story(ui, &feed.view);
                    }
                    for s in trips {
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(
                                    !s.riders.is_empty(),
                                    egui::Button::new(format!(
                                        "Follow {} ferry",
                                        time_of_day(s.id.start)
                                    ))
                                    .small(),
                                )
                                .clicked()
                            {
                                boat = Some(s);
                            }
                            for &resident in &s.riders {
                                let name = &d.people[resident].name;
                                let destination = &d.settlements[d.district(s.id.to)].name;
                                if ui
                                    .link(format!("{name} to {destination}"))
                                    .on_hover_text("Follow this passenger")
                                    .clicked()
                                {
                                    follow_resident = Some(resident);
                                }
                            }
                        });
                    }
                }
                if let Some((pilot, _)) = feed.view.bay_gangway_survey
                    && ui
                        .link(format!(
                            "Follow {} on the gangway survey",
                            d.people[pilot].name
                        ))
                        .clicked()
                {
                    follow_resident = Some(pilot);
                }
            }
            if layers.trails
                && let Some(resident) = open_ground(ui, feed, &mut landing_jump)
            {
                follow_resident = Some(resident);
            }
            if layers.places {
                ui.collapsing("Visit a settlement or building", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (id, town) in d.settlements.iter().enumerate() {
                            if ui.link(&town.name).clicked() {
                                town_jump = Some(id);
                            }
                        }
                        for id in place_names(feed) {
                            let room = &d.rooms[id];
                            if ui.link(&room.name).clicked() {
                                landing_jump = Some(id);
                            }
                        }
                    });
                });
                if let Some(counter) = feed.view.salt_counter {
                    if ui.link(salt_status(d, &feed.view, counter)).clicked() {
                        landing_jump = Some(counter.room);
                    }
                } else {
                    ui.weak("Salt counter stock unknown");
                }
            }
            if layers.power {
                for &(id, tint) in &feeders {
                    let room = &d.rooms[id];
                    let service = feed.view.reach_power.room_service(&room.key).label();
                    let reading = if room.key == sim_core::power::CAFE {
                        let (supply, cold) = feed.view.reach_power.cold_store(true);
                        let temperature = if cold { "cold" } else { "warm" };
                        format!(
                            "{} · {service} · cold store {temperature} · {supply}",
                            room.name
                        )
                    } else {
                        format!("{} · {service}", room.name)
                    };
                    if ui.link(egui::RichText::new(reading).color(tint)).clicked() {
                        landing_jump = Some(id);
                    }
                    observations::power(ui, feed, id);
                }
                if let Some(story) = observer::power_story::read(feed)
                    && ui.link("Trace the Workshop outage and repair").clicked()
                {
                    story_jump = Some(crate::chronicle::Page::Event(story.latest().id));
                }
            }
            if layers.ecology {
                landing_jump = ecology(ui, feed).or(landing_jump);
            }
        });
    ctx.data_mut(|data| data.insert_temp(layers_key, layers));
    let p = ctx
        .layer_painter(egui::LayerId::background())
        .with_clip_rect(ctx.available_rect());
    let xy = |x: f64, z: f64| {
        let height = crate::terrain::surface(&feed.ground, x, z).max(0.) as f32;
        project(Vec3::new(x as f32, height, z as f32))
    };
    let hover = (!ctx.is_pointer_over_area())
        .then(|| ctx.pointer_hover_pos())
        .flatten();
    let clicked = hover.filter(|_| ctx.input(|i| i.pointer.primary_clicked()));
    let drainage = &feed.view.drainage;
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
    if layers.trails {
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

    if layers.power
        && let Some(yard) = d
            .rooms
            .iter()
            .find(|room| room.key == sim_core::power::SITE)
    {
        for &(id, tint) in &feeders {
            let room = &d.rooms[id];
            let (Some(origin), Some(at)) = (xy(yard.x, yard.y), xy(room.x, room.y)) else {
                continue;
            };
            route(id, vec![origin, at], egui::Stroke::new(2.5_f32, tint));
            place_targets.push((id, at));
            p.circle_stroke(at, 5., (2., tint));
            if hover.is_some_and(|pt| pt.distance(at) < 8.) {
                let service = feed.view.reach_power.room_service(&room.key).label();
                label(
                    &p,
                    at - egui::vec2(0., 13.),
                    &format!("{} · {service}", room.name),
                    tint,
                );
            }
        }
    }
    if layers.transit {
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
    if layers.ecology {
        for ((x, y), (u, w), cells) in drainage.channels() {
            let width = (cells as f32 / 55.).sqrt().clamp(0.7, 2.5);
            if let (Some(a), Some(b)) = (xy(x, y), xy(u, w)) {
                p.line_segment([a, b], (width, blue));
            }
        }
        for pool in drainage.pools() {
            if let Some(c) = xy(pool.centre.0, pool.centre.1) {
                p.circle_filled(c, 1.6, blue);
            }
        }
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
    let mut map_targets = Vec::new();
    if layers.places {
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
        for (id, town) in d.settlements.iter().enumerate() {
            let room = &d.rooms[d.center(id)];
            let Some(c) = xy(room.x, room.y) else {
                continue;
            };
            if !p.clip_rect().contains(c) {
                continue;
            }
            map_targets.push((id, c));
            p.circle_filled(c, 4., MINT);
            label(&p, c + egui::vec2(0., 15.), &town.name, MINT);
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
            town_jump = nearest_chart_town(&map_targets, pt);
            landing_jump = route_hit.filter(|_| town_jump.is_none());
        }
    }
    if let Some((_, at)) = subject
        && let Some(c) = project(at)
    {
        p.circle_stroke(c, 11., (2., GOLD));
    }
    let handled = story_jump.is_some()
        || town_jump.is_some()
        || landing_jump.is_some()
        || boat.is_some()
        || follow_resident.is_some();
    if let Some(page) = story_jump {
        navigation::go(v, feed, watch, Destination::Chronicle(page), Source::Chart);
    } else if let Some(town) = town_jump {
        navigation::jump(v, watch, |v, _| {
            frame_settlement(v, feed, arrivals, town);
            v.ferry = None;
            v.room = None;
            v.peek = None;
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

fn nearest_chart_town(targets: &[(usize, Pos2)], pt: Pos2) -> Option<usize> {
    targets
        .iter()
        .filter(|(_, pos)| pt.distance(*pos) <= 12.)
        .min_by(|(_, a), (_, b)| pt.distance(*a).total_cmp(&pt.distance(*b)))
        .map(|&(id, _)| id)
}

#[test]
fn chart_town_click_picks_nearest_marker_not_open_water() {
    let targets = [(3, pos2(10., 10.)), (8, pos2(20., 10.))];
    assert_eq!(nearest_chart_town(&targets, pos2(18., 10.)), Some(8));
    assert_eq!(nearest_chart_town(&targets, pos2(1., 10.)), Some(3));
    assert_eq!(nearest_chart_town(&targets, pos2(10., 24.)), None);
}

const TRAIL: C = C::from_rgb(245, 221, 160);
const UNWORN: C = C::from_rgb(170, 190, 160);
const FAINT: C = C::from_rgb(214, 178, 112);
const DESIRE: C = C::from_rgb(196, 120, 60);
const AIR: C = C::from_rgb(218, 184, 255);
const CLOSED: C = C::from_rgb(255, 151, 129);

#[derive(Clone, Copy)]
struct Layers {
    places: bool,
    trails: bool,
    transit: bool,
    ecology: bool,
    power: bool,
}

impl Default for Layers {
    fn default() -> Self {
        Self {
            places: true,
            trails: true,
            transit: true,
            ecology: false,
            power: false,
        }
    }
}

pub(super) fn power_tint(service: sim_core::power::Service) -> C {
    use sim_core::power::Service;
    match service {
        Service::Normal => MINT,
        Service::Reduced => GOLD,
        Service::Unavailable => CLOSED,
    }
}

fn reach_feeders(d: &sim_core::Content, f: &bridge::Frame) -> Vec<(usize, C)> {
    d.rooms
        .iter()
        .enumerate()
        .filter(|(_, room)| sim_core::power::dependent_room(&room.key))
        .map(|(id, room)| (id, power_tint(f.reach_power.room_service(&room.key))))
        .collect()
}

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

fn latest_break(book: &crate::chronicle::Book) -> Option<&sim_core::SurgeIncident> {
    book.incidents.iter().rev().find(|incident| {
        incident
            .gangway_steps()
            .any(|step| step.kind == "gangway_broken")
    })
}

fn crossing_story(ui: &mut egui::Ui, f: &bridge::Frame) -> Option<crate::chronicle::Page> {
    let incident = latest_break(&f.chronicle)?;
    ui.group(|ui| {
        for kinds in [
            &["gangway_broken"][..],
            &["gangway_detour", "gangway_shift_delayed"],
            &[
                "gangway_crossing_resumed",
                "gangway_shift_resumed",
                "gangway_reopened",
            ],
        ] {
            if let Some(step) = incident
                .gangway_steps()
                .rfind(|step| kinds.contains(&step.kind.as_str()))
            {
                ui.label(format!(
                    "Day {}, {} · {}",
                    step.time / 1440 + 1,
                    time_of_day(step.time),
                    step.detail
                ));
            }
        }
        ui.link("Open the Lantern Bay surge story")
            .clicked()
            .then_some(crate::chronicle::Page::Incident(incident.id))
    })
    .inner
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

fn place_names(feed: &Feed) -> impl Iterator<Item = usize> + '_ {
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

fn ecology(ui: &mut egui::Ui, feed: &Feed) -> Option<usize> {
    let (d, f) = (&feed.data, &feed.view);
    let mut room = None;
    let day = f.minute / 1440;
    let rain = sim_core::geography::rain_mm(feed.seed, day);
    let weather = &f.weather;
    let visibility = if weather.fog {
        "fog"
    } else {
        "clear visibility"
    };
    let precipitation = if weather.precip {
        "precipitation now"
    } else {
        "dry now"
    };
    ui.label(format!(
        "{} °C · wind {} km/h · {visibility} · {precipitation} · {rain} mm rain today",
        weather.celsius, weather.wind_kmh
    ));
    ui.collapsing("Wildlife habitats", |ui| {
        for &(habitat, visibility) in &f.wildlife {
            let label = format!(
                "{} · {}",
                habitat.fauna.display_name(),
                visibility.caption()
            );
            if ui.link(label).clicked() {
                room = Some(habitat.room);
            }
        }
    });
    ui.collapsing("Water and resource survey", |ui| {
        for (i, resource) in d.resources.iter().enumerate() {
            let site = &d.landmarks[resource.site];
            let Some(stock) = f.resources.get(i) else {
                ui.label(format!("{} · stock unknown", resource.name));
                continue;
            };
            let mut line = format!(
                "{} · {} / {} kg at {}",
                resource.name, stock.source, resource.limit, site.name
            );
            if resource.key == "spring-water" {
                let refill = f.drainage.renewal(feed.seed, day + 1, resource, site);
                line.push_str(&format!(
                    " · {} kg stored · up to {refill} kg refill at midnight",
                    stock.stored
                ));
            }
            if let Some(sea) = f.seas.get(resource.site).and_then(Option::as_ref) {
                line.push_str(if sea.closed {
                    " · rough seas"
                } else {
                    " · open water"
                });
            }
            if let Some(destination) = resource.destination_room {
                if ui
                    .link(line)
                    .on_hover_text("Visit the stock's destination")
                    .clicked()
                {
                    room = Some(destination);
                }
            } else {
                ui.label(line);
            }
        }
    });
    room
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_workshop_fault_leaves_cafe_cold() {
        use sim_core::power::{CAFE, WORKSHOP};

        let before = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::ISLAND), 839);
        let after = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::ISLAND), 840);
        assert!(observer::power_story::read(&before).is_none());
        let control = reach_feeders(&before.data, &before.view);
        assert_eq!(control.len(), 2);
        assert!(control.iter().all(|&(_, tint)| tint == MINT));

        let story = observer::power_story::read(&after).unwrap();
        assert_eq!(after.data.rooms[story.workshop].key, WORKSHOP);
        assert!(!story.powered_now);
        let feeders = reach_feeders(&after.data, &after.view);
        assert!(feeders.contains(&(story.workshop, CLOSED)));
        assert!(
            feeders
                .iter()
                .any(|&(id, tint)| after.data.rooms[id].key == CAFE && tint == MINT)
        );
        assert_eq!(
            after.view.reach_power.cold_store(true),
            ("priority generator circuit", true)
        );
    }

    #[test]
    fn bay_ferry_chart_reports_a_real_break_and_recovery() {
        let (state, mut agents) = sim_core::Sim::initial_state(988, sim_core::VILLAGE);
        let ferry = state
            .data
            .rooms
            .iter()
            .position(|r| r.key == "bay-ferry")
            .unwrap();
        let mut staffed = sim_core::Sim::restore(state.clone(), agents.clone()).unwrap();
        for (person, agent) in state.data.people.iter().zip(&mut agents) {
            if person.job == ferry {
                agent.ill_until = 2080;
            }
        }
        let mut delayed = sim_core::Sim::restore(state, agents).unwrap();
        staffed.advance(3430);
        let control = bridge::Frame::read(&staffed, 0);
        let d = &staffed.state().data;
        let other = d.rooms[ferry].parent;
        assert_eq!(d.ferry_between(other, ferry), Some(ferry));
        assert_eq!(d.ferry_between(ferry, other), Some(ferry));
        assert_eq!(d.ferry_between(ferry, ferry), None);
        assert_eq!(control.bay_gangway_sound, Some(true));
        assert!(latest_break(&control.chronicle).is_none());

        delayed.advance(3300);
        let d = &delayed.state().data;
        let closed = bridge::Frame::read(&delayed, 0);
        assert_eq!(
            departure_status(d, &closed, ferry).1,
            "departures suspended · broken gangway"
        );
        assert!(latest_break(&closed.chronicle).is_some());

        delayed.advance(3430);
        let recovered = bridge::Frame::read(&delayed, 0);
        let incident = latest_break(&recovered.chronicle).unwrap();
        assert!(
            incident
                .gangway_steps()
                .any(|s| s.kind == "gangway_shift_delayed")
        );
        assert!(
            incident
                .gangway_steps()
                .any(|s| s.kind == "gangway_shift_resumed")
        );
        assert_eq!(recovered.bay_gangway_sound, Some(true));
        let d = &delayed.state().data;
        assert_eq!(departure_status(d, &recovered, ferry).0, BLUE);
        assert_eq!(departure_status(d, &control, ferry).0, BLUE);
    }
}

/// The open-ground lines, worst-worn last, each with how worn it looks and the
/// latest walker who cut across it or kept to the route. Returns a resident
/// to follow when one of their names is clicked.
fn open_ground(ui: &mut egui::Ui, feed: &Feed, place: &mut Option<usize>) -> Option<usize> {
    let d = &feed.data;
    if d.crossings().is_empty() {
        return None;
    }
    let mut lines: Vec<_> = (0..d.crossings().len())
        .map(|c| (c, crossings::line_surface(d, &feed.view.surfaces, c)))
        .collect();
    lines.sort_by_key(|(c, s)| (std::cmp::Reverse(s.tread), *c));
    let worn = lines.iter().filter(|(_, s)| s.tread > 0).count();
    let mut follow = None;
    egui::CollapsingHeader::new(format!(
        "Open ground · {worn} of {} lines walked",
        lines.len()
    ))
    .id_salt("open ground crossings")
    .show(ui, |ui| {
        for (c, surface) in lines {
            let x = &d.crossings()[c];
            let wear = crossings::Wear::of(surface.tread);
            let tint = match wear {
                crossings::Wear::Unworn => UNWORN,
                crossings::Wear::Faint => FAINT,
                crossings::Wear::Desire => DESIRE,
            };
            let choices = feed
                .view
                .crossing_choices
                .get(c)
                .cloned()
                .unwrap_or_default();
            let heading = if wear == crossings::Wear::Unworn {
                format!(
                    "{} ↔ {} · {}",
                    d.rooms[x.a].name,
                    d.rooms[x.b].name,
                    if surface.passes == 0 {
                        "unworn, never walked".to_owned()
                    } else {
                        format!("faded back to grass after {} passes", surface.passes)
                    }
                )
            } else {
                format!(
                    "{} ↔ {} · {} · tread {}% · {} passes",
                    d.rooms[x.a].name,
                    d.rooms[x.b].name,
                    wear.label(),
                    surface.tread,
                    surface.passes
                )
            };
            if ui.link(RichText::new(heading).color(tint)).clicked() {
                *place = Some(x.a);
            }
            ui.weak(format!(
                "Cut across {} times · kept to the route {} times",
                choices.taken, choices.kept
            ));
            for e in [&choices.last_taken, &choices.last_kept]
                .into_iter()
                .flatten()
            {
                ui.horizontal_wrapped(|ui| {
                    let when = format!(
                        "Day {} {}",
                        crate::chronicle::day_number(e.time / crate::chronicle::DAY),
                        time_of_day(e.time)
                    );
                    if ui
                        .link(&d.people[e.actor].name)
                        .on_hover_text("Follow this resident")
                        .clicked()
                    {
                        follow = Some(e.actor);
                    }
                    ui.label(RichText::new(format!("{when} · {}", e.detail)).small());
                });
            }
            ui.add_space(4.);
        }
    });
    follow
}
