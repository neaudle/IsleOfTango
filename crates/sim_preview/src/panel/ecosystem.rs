//! Island-scale relief, routes and live readings from the same feed as the scene.
use super::*;
use crate::navigation::{self, Destination, Source};

pub(super) fn window(
    ctx: &egui::Context,
    v: &mut View,
    feed: &Feed,
    watch: &mut observer::Watch,
    arrivals: Option<&crate::landmark::Arrivals>,
) {
    let d = &feed.data;
    let mut boat = None;
    let mut follow_resident = None;
    let mut town_jump = None;
    let mut landing_jump = None;
    let mut story_jump = None;
    let camera = v.focus;
    let subject = if let Some(s) = v.ferry.and_then(|id| feed.fleet.live.get(&id)) {
        Some(("Passenger ferry".to_owned(), s.deck()))
    } else if let Some(room) = v.room {
        d.rooms.get(room).map(|r| (r.name.clone(), center(r)))
    } else if (v.inspect || v.follow) && v.selected < feed.view.poses.len() {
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
    egui::Window::new("Island chart")
        .open(&mut v.atlas)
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
            let screen = ctx.content_rect();
            let width = 820_f32
                .min((screen.width() - 44.).max(240.))
                .min(((screen.height() - 290.) * 670. / 355.).max(400.));
            let scale = width / 670.;
            let (r, map) =
                ui.allocate_exact_size(egui::vec2(width, 355. * scale), egui::Sense::click());
            let p = ui.painter_at(r);
            p.rect_filled(r, 6., C::from_rgb(29, 63, 78));
            let xy = |x: f64, y: f64| {
                pos2(
                    r.left() + scale * (20. + ((x + 10000.) * 630. / d.span_m) as f32),
                    r.center().y + y as f32 * 0.01575 * scale,
                )
            };
            let key = egui::Id::new(("relief", feed.seed, d.span_m.to_bits()));
            let tex = ctx
                .data(|data| data.get_temp::<egui::TextureHandle>(key))
                .unwrap_or_else(|| {
                    let tex = ctx.load_texture(
                        "regional relief",
                        chart_image(feed.seed, d.span_m),
                        egui::TextureOptions::LINEAR,
                    );
                    ctx.data_mut(|data| data.insert_temp(key, tex.clone()));
                    tex
                });
            p.image(
                tex.id(),
                r,
                egui::Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                C::WHITE,
            );
            let drainage = &feed.view.drainage;
            let blue = C::from_rgb(97, 208, 235);
            let clicked = map.interact_pointer_pos().filter(|_| map.clicked());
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
                p.add(egui::Shape::line(points, stroke));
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
                        room.trail.iter().map(|&[x, y, _]| xy(x, y)).collect(),
                        egui::Stroke::new(1.5_f32, TRAIL),
                    );
                }
            }
            let feeders = reach_feeders(d, &feed.view);
            if layers.power
                && let Some(yard) = d
                    .rooms
                    .iter()
                    .find(|room| room.key == sim_core::power::SITE)
            {
                for &(id, tint) in &feeders {
                    let room = &d.rooms[id];
                    let at = xy(room.x, room.y);
                    route(
                        id,
                        vec![xy(yard.x, yard.y), at],
                        egui::Stroke::new(2.5, tint),
                    );
                    p.circle_stroke(at, 5., (2., tint));
                    if map.hover_pos().is_some_and(|pt| pt.distance(at) < 8.) {
                        label(&p, at - egui::vec2(0., 13.), &room.name, tint);
                    }
                }
            }
            let ferries: Vec<_> = d
                .rooms
                .iter()
                .enumerate()
                .filter(|(id, room)| {
                    matches!(room.portal, sim_core::Portal::Ferry)
                        && d.district(room.parent) != d.district(*id)
                })
                .collect();
            if layers.transit {
                for &(id, _) in &ferries {
                    let lane = ferry::lane(d, &feed.fleet.piers, id);
                    let points = lane.points().iter().map(|&[x, y, _]| xy(x, y)).collect();
                    let (tint, _) = departure_status(d, &feed.view, id);
                    route(
                        id,
                        points,
                        egui::Stroke::new(if tint == CLOSED { 3_f32 } else { 2_f32 }, tint),
                    );
                }
                for sailing in feed.fleet.live.values() {
                    let at = sailing.hull.translation;
                    let c = xy(at.x.into(), at.z.into());
                    p.circle_filled(c, 5., GOLD);
                    p.circle_stroke(c, 5., (1., C::from_gray(30)));
                    if clicked.is_some_and(|pt| pt.distance(c) <= 7.) {
                        boat = Some(sailing);
                    }
                }
                if let Some((pilot, ferry)) = feed.view.bay_gangway_survey {
                    let origin = &d.rooms[feed.view.poses[pilot].room];
                    let destination = &d.rooms[ferry];
                    let [a, b] = [xy(origin.x, origin.y), xy(destination.x, destination.y)];
                    for dash in 0..24 {
                        let t = dash as f32 / 24.;
                        p.line_segment([a.lerp(b, t), a.lerp(b, t + 0.025)], (1.5, AIR));
                    }
                    let at = location(feed, pilot);
                    let c = xy(at.x.into(), at.z.into());
                    p.circle_filled(c, 5., AIR);
                    if clicked
                        .is_some_and(|pt| pt.distance(c) <= 7. || near_line(&[a, b], pt) <= 5.)
                    {
                        follow_resident = Some(pilot);
                    }
                }
            }
            if layers.ecology {
                for ((x, y), (u, w), cells) in drainage.channels() {
                    let width = (cells as f32 / 55.).sqrt().clamp(0.7, 2.5);
                    p.line_segment([xy(x, y), xy(u, w)], (width, blue));
                }
                for pool in drainage.pools() {
                    p.circle_filled(xy(pool.centre.0, pool.centre.1), 1.6, blue);
                }
                for (mark, site) in d.landmarks.iter().zip(d.landmark_sites()) {
                    let c = xy(mark.x, mark.y);
                    p.circle_filled(c, if site.resources > 0 { 3. } else { 1.5 }, C::WHITE);
                    if map.hover_pos().is_some_and(|pt| pt.distance(c) < 7.) {
                        label(&p, c - egui::vec2(0., 13.), &mark.name, C::WHITE);
                    }
                }
                for &(habitat, visibility) in &feed.view.wildlife {
                    let [x, y, _] = habitat.center;
                    let c = xy(x, y);
                    place_targets.push((habitat.room, c));
                    p.circle_stroke(c, 5., (2., MINT));
                    if map.hover_pos().is_some_and(|pt| pt.distance(c) < 10.) {
                        label(&p, c - egui::vec2(0., 13.), visibility.caption(), MINT);
                    }
                }
            }
            let mut map_targets = Vec::new();
            if layers.places {
                for id in place_names(feed) {
                    let room = &d.rooms[id];
                    let c = xy(room.x, room.y);
                    place_targets.push((id, c));
                    p.rect_filled(
                        egui::Rect::from_center_size(c, egui::vec2(6., 6.)),
                        1.,
                        GOLD,
                    );
                    if map.hover_pos().is_some_and(|pt| pt.distance(c) < 8.) {
                        label(&p, c - egui::vec2(0., 13.), &room.name, GOLD);
                    }
                }
                for (id, town) in d.settlements.iter().enumerate() {
                    let room = &d.rooms[d.center(id)];
                    let c = xy(room.x, room.y);
                    if !r.contains(c) {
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
            let ruler = pos2(r.left() + 18., r.bottom() - 18.);
            let five_km = (xy(5000., 0.) - xy(0., 0.)).x;
            p.line_segment([ruler, ruler + egui::vec2(five_km, 0.)], (2., C::WHITE));
            p.text(
                ruler - egui::vec2(0., 4.),
                egui::Align2::LEFT_BOTTOM,
                "5 km",
                FontId::proportional(12.),
                C::WHITE,
            );
            let camera = xy(f64::from(camera.x), f64::from(camera.z));
            p.rect_stroke(
                egui::Rect::from_center_size(camera, egui::vec2(15., 15.)),
                1.,
                egui::Stroke::new(2_f32, C::WHITE),
                egui::StrokeKind::Inside,
            );
            if let Some((_, at)) = subject {
                p.circle_stroke(
                    xy(f64::from(at.x), f64::from(at.z)),
                    11.,
                    egui::Stroke::new(2_f32, GOLD),
                );
            }
            ui.horizontal_wrapped(|ui| {
                ui.label("□ Camera");
                if let Some((name, _)) = &subject {
                    ui.colored_label(GOLD, format!("○ {name}"));
                }
                if layers.places {
                    ui.colored_label(MINT, "● Settlement");
                    ui.colored_label(GOLD, "■ Building");
                }
                if layers.trails {
                    ui.colored_label(TRAIL, "Land trail");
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
                for (id, room) in ferries {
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
                for (id, tint) in feeders {
                    let room = &d.rooms[id];
                    let service = if tint == CLOSED {
                        "power out"
                    } else {
                        "powered"
                    };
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

fn chart_image(seed: u64, span: f64) -> egui::ColorImage {
    let mut pixels = Vec::with_capacity(670 * 355);
    let mut above = [0.; 670];
    for j in 0..355 {
        let mut left = 0.;
        for (i, north) in above.iter_mut().enumerate() {
            let z = sim_core::geography::relief(
                seed,
                (i as f64 - 19.5) * span / 630. - 10000.,
                (j as f64 - 177.) / 0.01575,
            );
            let rgb = if z < -140. {
                [21, 51, 73]
            } else if z < -45. {
                [27, 76, 97]
            } else if z < 0. {
                [46, 111, 125]
            } else if z < 9. {
                [197, 181, 137]
            } else if z < 100. {
                [102, 140, 96]
            } else if z < 320. {
                [139, 151, 102]
            } else if z < 650. {
                [146, 129, 109]
            } else if z < 990. {
                [142, 144, 148]
            } else {
                [222, 232, 236]
            };
            let shade = if i == 0 || j == 0 {
                1.
            } else {
                1. + ((2. * z - left - *north) / 130.).clamp(-0.38, 0.35)
            };
            let [r, g, b] = rgb.map(|c| (c as f64 * shade) as u8);
            pixels.push(C::from_rgb(r, g, b));
            *north = z;
            left = z;
        }
    }
    egui::ColorImage::new([670, 355], pixels)
}

const TRAIL: C = C::from_rgb(245, 221, 160);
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

fn reach_feeders(d: &sim_core::Content, f: &bridge::Frame) -> Vec<(usize, C)> {
    d.rooms
        .iter()
        .enumerate()
        .filter(|(_, room)| sim_core::power::dependent_room(&room.key))
        .map(|(id, room)| {
            let tint = if f.reach_power.room_powered(&room.key) {
                MINT
            } else {
                CLOSED
            };
            (id, tint)
        })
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
