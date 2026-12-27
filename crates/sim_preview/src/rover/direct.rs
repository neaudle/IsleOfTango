//! Directing the bot from above. The camera stays over it, the way it is
//! going is drawn on the ground, and a click on a building or on the ground
//! beside one sends it there. Nothing here moves the bot: an order is the
//! same `RoverSend` the rail menu gives, and the island works out the way.
use super::*;
use crate::theme::*;
use sim_core::{shift_berth, shift_route};

/// How near the ground under the pointer a place has to be to be meant.
const REACH: f32 = 35.;
/// The ring drawn round a place, metres.
const RING: f32 = 1.7;

#[derive(Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Direct {
    pub(super) on: bool,
    /// The camera keeps over the bot until the player pans away.
    stay: bool,
    last: Vec3,
    /// The place last ordered, and for how many seconds.
    order: Option<(usize, f32)>,
}

/// Where the pointer's ray meets the ground.
fn ground_under(feed: &Feed, ray: Ray3d, guess: f32) -> Option<Vec3> {
    if ray.direction.y > -0.05 {
        return None;
    }
    let mut y = guess;
    let mut at = Vec3::ZERO;
    for _ in 0..4 {
        at = ray.get_point((y - ray.origin.y) / ray.direction.y);
        y = crate::roadbed::ground(feed, f64::from(at.x), f64::from(at.z));
    }
    Some(at.with_y(y))
}

fn berth(feed: &Feed, room: usize) -> Vec3 {
    ground(feed, scene::world(shift_berth(&feed.data, room)))
}

/// The place a click here would send the bot to: the building under the
/// pointer, else whichever place is nearest that spot of ground.
fn place_under(feed: &Feed, v: &crate::View, ray: Ray3d) -> Option<usize> {
    let d = &feed.data;
    let depot = feed.view.salt_stops.first()?.depot;
    let town = d.district(depot);
    let roofed = crate::scene_pick::room(d, ray, v.show_upper, v.roofs, None)
        .map(|(room, _)| room)
        .filter(|&room| d.district(room) == town);
    roofed.or_else(|| {
        let at = ground_under(feed, ray, v.rover.pos.y)?;
        (0..d.rooms.len())
            .filter(|&room| d.district(room) == town && d.rooms[room].z == 0.)
            .map(|room| (berth(feed, room).xz().distance(at.xz()), room))
            .filter(|&(far, _)| far < REACH)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, room)| room)
    })
}

impl Rover {
    pub fn directing(&self) -> bool {
        self.direct.on
    }

    pub fn stop_directing(&mut self) {
        self.direct.on = false;
    }

    /// Send it somewhere, starting it working first if it was parked.
    fn order(&mut self, feed: &Feed, room: usize) -> bool {
        let working = feed.view.rover_shift.as_ref().is_some_and(|s| s.placed() && s.working());
        if !working {
            if !self.can_leave(feed) {
                return false;
            }
            self.leave(feed);
        }
        let _ = feed.input.try_send(Cmd::RoverSend(Some(room)));
        self.direct.order = Some((room, 0.));
        true
    }
}

/// Start directing: the camera goes over the bot and the island runs at a
/// pace a bot on its own can be watched at.
pub fn direct_begin(v: &mut crate::View, feed: &Feed, watch: &mut crate::observer::Watch) {
    if feed.view.salt_stops.is_empty() {
        return;
    }
    if !v.rover.exists() {
        v.rover.init(feed);
    }
    let at = v.rover.place();
    crate::navigation::jump(v, watch, |v, watch| {
        watch.stop_tour(v);
        v.release_follow();
        v.inspect = false;
        v.room = None;
        v.atlas = false;
        v.aim = at;
        v.focus = at;
        v.span = v.span.clamp(40., 90.);
        v.zoom = v.span;
    });
    v.rover.direct = Direct { on: true, stay: true, last: at, order: None };
    if feed.view.speed < 10 {
        let _ = feed.input.try_send(Cmd::Rate(10));
    }
}

fn ring(painter: &egui::Painter, feed: &Feed, project: &impl Fn(Vec3) -> Option<egui::Pos2>, at: Vec3, color: egui::Color32, width: f32) {
    let points: Vec<egui::Pos2> = (0..=28)
        .filter_map(|k| {
            let a = k as f32 / 28. * std::f32::consts::TAU;
            project(ground(feed, at + Vec3::new(a.cos(), 0., a.sin()) * RING) + Vec3::Y * 0.08)
        })
        .collect();
    if points.len() == 29 {
        painter.add(egui::Shape::line(points, egui::Stroke::new(width, color)));
    }
}

fn tag(painter: &egui::Painter, at: egui::Pos2, text: &str, color: egui::Color32) {
    let galley = painter.layout_no_wrap(text.to_owned(), egui::FontId::proportional(13.5), color);
    let rect = egui::Rect::from_center_size(at, galley.size() + egui::vec2(14., 8.));
    painter.rect_filled(rect, 6., NIGHT.gamma_multiply(0.85));
    painter.galley(rect.min + egui::vec2(7., 4.), galley, color);
}

/// One frame of directing. `over` is whether the pointer is on a panel;
/// `ray` turns a place on screen into a line into the world. Returns true
/// while a click on the world is an order and nothing else.
pub fn direct(
    ctx: &egui::Context,
    v: &mut crate::View,
    feed: &Feed,
    watch: &crate::observer::Watch,
    over: bool,
    ray: impl Fn(egui::Pos2) -> Option<Ray3d>,
    project: impl Fn(Vec3) -> Option<egui::Pos2>,
) -> bool {
    if !v.rover.direct.on {
        return false;
    }
    if v.rover.active || v.rover.requested || v.follow || watch.auto || v.atlas || !v.rover.exists() {
        v.rover.direct.on = false;
        return false;
    }
    let d = &feed.data;
    let bot = v.rover.pos;
    let dt = ctx.input(|i| i.stable_dt).min(0.1);
    // Over the bot, until the player pans somewhere else.
    if v.rover.direct.stay {
        if v.aim.xz().distance(v.rover.direct.last.xz()) > 0.02 {
            v.rover.direct.stay = false;
        } else {
            v.aim = bot;
            v.rover.direct.last = bot;
        }
    }
    let painter = ctx.layer_painter(egui::LayerId::background()).with_clip_rect(ctx.available_rect());
    let shift = feed.view.rover_shift.as_ref().filter(|s| s.placed());
    let working = shift.filter(|s| s.working());
    // The way it is going, from its wheels to the door it is making for.
    if let Some(s) = working {
        let mut way: Vec<egui::Pos2> = project(bot + Vec3::Y * 0.1).into_iter().collect();
        way.extend(
            shift_route(d, s, feed.view.visual_time())
                .into_iter()
                .filter_map(|p| project(ground(feed, scene::world(p)) + Vec3::Y * 0.1)),
        );
        let goal = s.trip.as_ref().map(|t| t.to).or(s.hold.then_some(s.room));
        if let Some(door) = goal.filter(|_| way.len() > 2).and_then(|room| project(berth(feed, room) + Vec3::Y * 0.1)) {
            way.push(door);
        }
        if way.len() > 2 {
            painter.add(egui::Shape::line(way.clone(), egui::Stroke::new(6_f32, NIGHT.gamma_multiply(0.45))));
            painter.add(egui::Shape::dashed_line(&way, egui::Stroke::new(2.5_f32, GLASS), 9., 6.));
        }
        if let Some(room) = goal {
            let at = berth(feed, room);
            ring(&painter, feed, &project, at, LAMP, 2.5);
            if let Some(p) = project(at + Vec3::Y * 2.2) {
                let name = d.rooms[room].spoken();
                let text = if s.trip.is_some() { format!("To {name}") } else { format!("Waiting at {name}") };
                tag(&painter, p, &text, LAMP);
            }
        }
    }
    // A fresh order answers at once, before the island has planned the way.
    if let Some((room, age)) = &mut v.rover.direct.order {
        *age += dt;
        let (room, age) = (*room, *age);
        if age > 1.2 {
            v.rover.direct.order = None;
        } else {
            let fade = (1. - age / 1.2).clamp(0., 1.);
            ring(&painter, feed, &project, berth(feed, room), BRIGHT.gamma_multiply(fade), 2. + 6. * fade);
        }
    }
    // What a click here would do.
    let pointer = ctx.pointer_hover_pos().filter(|_| !over);
    let aimed = pointer.and_then(|p| ray(p)).and_then(|ray| place_under(feed, v, ray));
    if let (Some(p), Some(room)) = (pointer, aimed) {
        ring(&painter, feed, &project, berth(feed, room), GLASS, 2.);
        tag(&painter, p + egui::vec2(0., -26.), &format!("Send it to {}", d.rooms[room].spoken()), GLASS);
    }
    if let Some(room) = aimed
        && ctx.input(|i| i.pointer.primary_clicked())
    {
        v.rover.order(feed, room);
    }
    // What it is doing and what to do with it, under the bot itself.
    let anchor = project(bot)
        .filter(|p| ctx.available_rect().shrink(40.).contains(*p))
        .map_or_else(
            || egui::pos2(ctx.available_rect().center().x, ctx.available_rect().bottom() - 90.),
            |p| p + egui::vec2(0., 64.),
        );
    let (text, trouble) = super::status(feed).unwrap_or_else(|| ("Parked · click a place to send it".into(), false));
    let (mut drive, mut done, mut stop, mut hold, mut stay) = (false, false, false, None, false);
    egui::Area::new(egui::Id::new("rover_direct"))
        .pivot(egui::Align2::CENTER_TOP)
        .fixed_pos(anchor)
        .show(ctx, |ui| {
            egui::Frame::new().fill(NIGHT.gamma_multiply(0.9)).corner_radius(8).inner_margin(8).show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new(text).size(14.).color(if trouble { TROUBLE } else { BRIGHT }));
                    ui.horizontal(|ui| {
                        let button = |ui: &mut egui::Ui, name: &str, hint: &str| {
                            ui.add(egui::Button::new(egui::RichText::new(name).size(13.5).color(LAMP)).fill(PANEL))
                                .on_hover_text(hint.to_owned())
                                .clicked()
                        };
                        drive = button(ui, "Drive", "Take the wheel where it stands");
                        if let Some(s) = working {
                            if s.hold {
                                if button(ui, "Carry on", "Back to its own round") {
                                    hold = Some(None);
                                }
                            } else if button(ui, "Wait", "Stop at the end of this stretch and wait") {
                                hold = Some(Some(s.trip.as_ref().map_or(s.room, |t| t.to)));
                            }
                            stop = button(ui, "Park", "End its round. It parks where it is");
                        }
                        if !v.rover.direct.stay {
                            stay = button(ui, "Back to it", "Bring the camera back over the bot");
                        }
                        done = button(ui, "Done", "Stop directing (Esc)");
                    });
                    if working.is_none_or(|s| s.trip.is_none()) {
                        ui.label(egui::RichText::new("Click a building, or the ground by one, to send it there").size(12.).color(FADED));
                    }
                });
            });
        });
    if let Some(order) = hold {
        let _ = feed.input.try_send(Cmd::RoverSend(order));
    }
    if stop {
        let _ = feed.input.try_send(Cmd::RoverShift(None));
    }
    if stay {
        v.aim = bot;
        v.rover.direct.last = bot;
        v.rover.direct.stay = true;
    }
    if drive {
        v.rover.requested = true;
    }
    if drive || done {
        v.rover.direct.on = false;
    }
    true
}

#[test]
fn a_click_sends_a_parked_bot_and_its_way_is_known() {
    let mut feed = Feed::at(42, 9 * 60);
    let mut r = Rover::default();
    r.init(&feed);
    let stop = feed.view.salt_stops[0].clone();
    // Looking straight down at the shop's berth picks that shop or a place beside it.
    let at = berth(&feed, stop.station);
    let down = Ray3d::new(at + Vec3::Y * 80., Dir3::NEG_Y);
    let under = ground_under(&feed, Ray3d::new(at + Vec3::new(8., 60., 6.), Dir3::new(Vec3::new(-8., -60., -6.)).unwrap()), 0.).unwrap();
    assert!(under.distance(at) < 0.6, "{under:?} is not {at:?}");
    let v = crate::View::default();
    let aimed = place_under(&feed, &v, down).expect("a place under the pointer");
    assert_eq!(feed.data.district(aimed), feed.data.district(stop.depot));
    assert!(berth(&feed, aimed).xz().distance(at.xz()) < REACH);
    // An order to a parked bot starts it working and sends it.
    assert!(r.order(&feed, stop.station));
    feed.input.send(Cmd::Rate(60)).unwrap();
    let mut routed = false;
    for _ in 0..3000 {
        feed.refresh();
        if let Some(s) = feed.view.rover_shift.as_ref() {
            assert!(s.hold || s.trip.is_some() || s.sent.is_some(), "the order was dropped");
            routed |= shift_route(&feed.data, s, feed.view.visual_time()).len() > 2;
            if routed && s.trip.is_none() && s.room == stop.station {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    feed.input.send(Cmd::Rate(0)).unwrap();
    let s = feed.view.rover_shift.clone().expect("left working by the order");
    assert!(routed, "no way was ever drawn: {:?}", s.notes);
    assert!(s.room == stop.station || !s.working() || s.trip.is_some(), "it went somewhere else: {:?}", s.notes);
}
