//! The bot with nobody at the wheel. Left working, the island says where
//! it is and what it is about (`sim_core::bot_shift`); this draws it there,
//! words what it is doing, and reads back what happened when the driver
//! returns. The rail's bot button finds it, drives it, and directs it.
use crate::console::Keys as _;
use super::*;
use crate::theme::*;
use sim_core::{BotErrand, Fit, Shift, ShiftEnd, Snagged, shift_pose};

/// How the bot was last drawn while the island had it.
#[derive(Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Alone {
    live: bool,
    odometer: f32,
    clock: f32,
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn span(minutes: u64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// The shift the island is running, if the bot is where the island says.
fn placed(feed: &Feed) -> Option<&Shift> {
    feed.view.rover_shift.as_ref().filter(|s| s.placed())
}

/// What a bot left to itself is doing, in a few words.
pub fn status(feed: &Feed) -> Option<(String, bool)> {
    let s = placed(feed)?;
    let d = &feed.data;
    let now = feed.view.minute;
    let name = |who: usize| first(&d.people[who].name).to_string();
    let place = |room: usize| d.rooms[room].spoken();
    if let Some((_, end)) = s.ended {
        return Some(match end {
            ShiftEnd::Flat => (format!("Dead in the road by {} · cell flat", place(s.room)), true),
            ShiftEnd::Fetched => ("Wheeled home · on the depot lead".into(), false),
            ShiftEnd::Grounded => ("Carried home · facing the depot wall".into(), true),
            ShiftEnd::Wheel => ("Parked".into(), false),
        });
    }
    let kit = &feed.view.rover_kit;
    let Some(trip) = &s.trip else {
        return Some(if kit.plugged {
            (format!("Charging itself · {}%", kit.charge * 100 / kit.cell()), false)
        } else if s.hold {
            (format!("Waiting at {}", place(s.room)), false)
        } else {
            ("Working alone · looking for a job".into(), false)
        });
    };
    if let Some(snag) = trip.stuck(now) {
        let how = match snag.cause {
            Snagged::Step => "Stuck on a step",
            Snagged::Mud => "Stuck in the wet",
            Snagged::Slope => "Can’t get up the slope",
            Snagged::Rut => "Wheel in a rut",
            Snagged::Lost => "Lost",
            Snagged::Tipped => "On its side",
        };
        let tail = match snag.helper {
            Some((who, since)) if now >= since + 2 => format!("{} has got it", name(who)),
            Some((who, _)) => format!("{} is coming", name(who)),
            None => format!("{} · nobody has seen it", span(now.saturating_sub(snag.at))),
        };
        return Some((format!("{how} · {tail}"), true));
    }
    let text = match trip.errand {
        BotErrand::Load { station } => format!("Fetching salt for {}", place(station)),
        BotErrand::Stock { station } => format!("Taking salt to {}", place(station)),
        BotErrand::Fetch { .. } => format!("Fetching a plate from {}", place(trip.to)),
        BotErrand::Deliver { to } => format!("Taking a plate to {}", name(to)),
        BotErrand::Home => "Going home to charge".into(),
        BotErrand::Go => format!("Going to {}", place(trip.to)),
    };
    Some((text, false))
}

impl Rover {
    /// Where the bot stands, as the island counts places.
    fn waypoint(&self) -> (sim_core::Waypoint, f64) {
        let dir = Quat::from_rotation_y(self.yaw) * Vec3::NEG_Z;
        (
            [f64::from(self.pos.x), f64::from(self.pos.z), f64::from(self.pos.y)],
            f64::from(dir.z).atan2(f64::from(dir.x)),
        )
    }

    /// Whether it can be left to itself now: not on the bench or facing
    /// the wall, and with nothing in the claw or mid-lift.
    pub(super) fn can_leave(&self, feed: &Feed) -> bool {
        let f = &feed.view;
        f.rover_grounded.is_none()
            && f.rover_bench.is_none()
            && f.rover_kit.fitting.is_none()
            && !self.assisting()
            && self.hand.idle()
            && self.spill.is_none()
    }

    /// Leave it working from where it stands.
    pub(super) fn leave(&mut self, feed: &Feed) {
        let (at, heading) = self.waypoint();
        let _ = feed.input.try_send(Cmd::RoverShift(Some((at, heading))));
    }

    /// Brings the camera over the bot wherever it stands. Nothing moves
    /// while the player is at its wheel or directing it: the camera is
    /// already there.
    pub fn find(v: &mut crate::View, watch: &mut crate::observer::Watch) {
        if !v.rover.exists() || v.rover.active || v.rover.directing() {
            return;
        }
        let at = v.rover.place();
        crate::navigation::jump(v, watch, |v, _| {
            v.release_follow();
            v.room = None;
            v.atlas = false;
            v.aim = at;
            v.focus = at;
            v.span = 45.;
            v.zoom = 45.;
        });
    }

    /// Whether there is a bot in the world to find yet.
    pub fn exists(&self) -> bool {
        self.initialized
    }

    pub fn place(&self) -> Vec3 {
        self.pos
    }

    /// With nobody at the wheel the island moves it: follow where the
    /// island has it, weaving as it rolls and fidgeting where it stuck.
    pub(super) fn alone_step(&mut self, feed: &Feed, dt: f32) {
        // The bot is on the island whether or not anyone has asked for it
        // yet: it stands in its bay at the depot from the first morning.
        if !self.initialized {
            if feed.view.salt_stops.is_empty() {
                return;
            }
            self.init(feed);
        }
        let Some(shift) = placed(feed) else {
            self.alone.live = false;
            return;
        };
        let now = feed.view.visual_time();
        let pose = shift_pose(&feed.data, shift, now);
        let dir = Vec3::new(pose.heading.cos() as f32, 0., pose.heading.sin() as f32);
        let side = dir.cross(Vec3::Y);
        let mut at = scene::world(pose.xyz);
        let mut yaw = (-dir.x).atan2(-dir.z);
        self.alone.clock += dt;
        let t = self.alone.clock;
        let mut spin = 0.;
        if pose.rolling {
            // Nobody is steering. Without feelers it corrects late, and
            // too much.
            let sure = if feed.view.rover_kit.has(Fit::Feelers) { 0.35 } else { 1. };
            let swing = self.alone.odometer * 0.33;
            at += side * sure * (0.32 * swing.sin() + 0.12 * (swing * 2.3).sin());
            yaw += sure * 0.22 * swing.cos();
        }
        let mut jolt = Vec2::ZERO;
        match pose.stuck {
            Some(Snagged::Step) => {
                let try_it = (t * 2.2).sin().max(0.);
                jolt.x = 0.16 * try_it;
                at -= dir * 0.1 * try_it;
                spin = 9.;
            }
            Some(Snagged::Mud) => {
                jolt.y = 0.09 + 0.02 * (t * 7.).sin();
                yaw += 0.06 * (t * 5.).sin();
                spin = 16.;
            }
            Some(Snagged::Slope) => {
                let cycle = (t * 0.5).fract();
                let up = if cycle < 0.6 { cycle / 0.6 } else { (1. - cycle) / 0.4 };
                at += dir * (up - 0.5) * 0.9;
                spin = if cycle < 0.6 { 5. } else { -7. };
            }
            Some(Snagged::Rut) => {
                yaw += t * 0.9;
                jolt.y = 0.13;
                spin = 4.;
            }
            Some(Snagged::Lost) => {
                yaw += 1.1 * (t * 0.7).sin() * (0.6 + 0.4 * (t * 0.23).sin());
            }
            Some(Snagged::Tipped) | None => {}
        }
        let at = ground(feed, at);
        if !self.alone.live || self.pos.distance(at) > 25. {
            // The first sight of it, or somebody carried it: no gliding
            // across town.
            self.alone.live = true;
            self.pos = at;
            self.yaw = yaw;
        } else {
            let ease = 1. - (-dt * 7.).exp();
            let next = self.pos.lerp(at, ease);
            let moved = (next - self.pos).with_y(0.).length();
            self.alone.odometer += moved;
            self.wheel -= moved / 0.19;
            self.pos = ground(feed, next);
            let turn = (yaw - self.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            self.yaw += turn * ease;
        }
        self.wheel -= spin * dt;
        self.set_velocity(Vec3::ZERO);
        self.bumps.jolt = jolt;
        self.springs_step(feed, dt);
        self.settle(feed);
    }

    /// A line to draw over the bot while it is out by itself.
    pub fn alone_label(&self, feed: &Feed) -> Option<(Vec3, String, bool)> {
        if self.active || !self.initialized || self.direct.on {
            return None;
        }
        let (text, trouble) = status(feed)?;
        Some((self.pos, format!("Your bot · {text}"), trouble))
    }

    /// What happened while the driver was away, until they have read it.
    pub(super) fn report(&self, ctx: &egui::Context, feed: &Feed) {
        let Some(s) = feed.view.rover_shift.as_ref().filter(|s| s.taken) else { return };
        let kit = &feed.view.rover_kit;
        let until = s.ended.map_or(feed.view.minute, |(t, _)| t);
        let away = until.saturating_sub(s.since);
        if s.notes.is_empty() && away < 10 {
            let _ = feed.input.try_send(Cmd::RoverShiftRead);
            return;
        }
        let mut read = false;
        egui::Area::new(egui::Id::new("rover_report"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0., 14.))
            .show(ctx, |ui| {
                egui::Frame::new().fill(NIGHT).corner_radius(8).inner_margin(10).show(ui, |ui| {
                    ui.set_max_width(430.);
                    ui.label(egui::RichText::new(format!("Left working for {}", span(away))).size(16.).color(BRIGHT).strong());
                    let tips = kit.earned.saturating_sub(s.earned);
                    let metres = kit.odometer.saturating_sub(s.odometer);
                    let mut sum = vec![
                        format!("{} {}", s.bags, if s.bags == 1 { "bag" } else { "bags" }),
                        format!("{} {}", s.plates, if s.plates == 1 { "plate" } else { "plates" }),
                        format!("{tips} in tips"),
                        format!("{metres} m"),
                    ];
                    if s.snags > 0 {
                        sum.push(format!("stuck {}×", s.snags));
                    }
                    if s.knocks > 0 {
                        sum.push(format!("hit {} {}", s.knocks, if s.knocks == 1 { "person" } else { "people" }));
                    }
                    ui.label(egui::RichText::new(sum.join(" · ")).size(13.).color(LAMP));
                    notes(ui, feed, s, 8);
                    if s.notes.is_empty() {
                        ui.label(egui::RichText::new("Nothing came up.").size(13.).color(FADED));
                    }
                    let button = egui::Button::new(egui::RichText::new("Read").size(14.).color(LAMP)).fill(PANEL);
                    read = ui.add(button).clicked();
                });
            });
        if read {
            let _ = feed.input.try_send(Cmd::RoverShiftRead);
        }
    }
}

/// How dirty it is, who last cleaned it, and what people have left on it.
fn looks(ui: &mut egui::Ui, feed: &Feed) {
    let f = &feed.view;
    let grime = sim_core::Grime::of(f.rover_kit.soil);
    let mut line = grime.words().to_string();
    if let Some(c) = f.rover_looks.cleaned {
        let who = first(&feed.data.people[c.by].name);
        let day = c.at / 1440 + 1;
        let how = if c.hose { "hosed it down" } else { "wiped it down" };
        line += &format!(" · {who} {how} on day {day}");
    } else if grime != sim_core::Grime::Clean {
        line += " · the depot will hose it off";
    }
    let ink = if grime == sim_core::Grime::Caked { LAMP } else { FADED };
    ui.label(egui::RichText::new(line).size(12.5).color(ink));
    if !f.rover_wear.is_empty() {
        ui.label(egui::RichText::new("Wearing").size(12.5).color(GLASS));
        for text in &f.rover_wear {
            ui.label(egui::RichText::new(text).size(12.5).color(PARCHMENT));
        }
    }
}

fn notes(ui: &mut egui::Ui, feed: &Feed, s: &Shift, most: usize) {
    let skip = s.notes.len().saturating_sub(most);
    for n in s.notes.iter().skip(skip) {
        let (h, m) = (n.minute % 1440 / 60, n.minute % 60);
        let day = n.minute / 1440 + 1;
        let today = feed.view.minute / 1440 + 1;
        let when = if day == today { format!("{h:02}:{m:02}") } else { format!("day {day} {h:02}:{m:02}") };
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(when).size(12.5).color(FADED));
            ui.label(egui::RichText::new(&n.text).size(13.).color(if n.bad { TROUBLE } else { PARCHMENT }));
        });
    }
}

/// The rail's bot button: where it is, what it is doing, and what to do
/// with it. Returns true when the menu should shut.
pub fn menu(ui: &mut egui::Ui, v: &mut crate::View, feed: &Feed, watch: &mut crate::observer::Watch) -> bool {
    let f = &feed.view;
    let d = &feed.data;
    let mut shut = false;
    ui.set_max_width(330.);
    ui.label(egui::RichText::new("Your delivery bot").size(16.).color(BRIGHT).strong());
    let working = placed(feed).filter(|s| s.working());
    let line = match status(feed) {
        Some((text, trouble)) => egui::RichText::new(text).color(if trouble { TROUBLE } else { GLASS }),
        None if v.rover.active => egui::RichText::new("You are driving it").color(GLASS),
        None if v.rover.exists() && !v.rover.at_bay() => egui::RichText::new("Parked where you left it").color(FADED),
        None => egui::RichText::new("Waiting at the salt depot").color(FADED),
    };
    ui.label(line.size(13.5));
    let kit = &f.rover_kit;
    ui.label(
        egui::RichText::new(format!(
            "Cell {}% · tyres {}% worn · {} tips in hand",
            kit.charge * 100 / kit.cell(),
            (kit.tread * 100 / sim_core::TREAD).min(100),
            kit.tips
        ))
        .size(12.5)
        .color(FADED),
    );
    looks(ui, feed);
    ui.separator();
    if !v.rover.active
        && !f.salt_stops.is_empty()
        && !v.rover.directing()
        && ui
            .button("Direct it from above")
            .on_hover_text("The camera stays over the bot. Click a building, or the ground by one, to send it there")
            .clicked()
    {
        direct_begin(v, feed, watch);
        shut = true;
    }
    if !v.rover.active && !f.salt_stops.is_empty() && ui.key("Drive it").on_hover_text("Take the wheel where it stands").clicked() {
        v.rover.requested = true;
        shut = true;
    }
    if let Some(s) = working {
        if ui.key("Stop it here").on_hover_text("End its round. It parks where it is").clicked() {
            let _ = feed.input.try_send(Cmd::RoverShift(None));
            shut = true;
        }
        if s.hold {
            if ui.key("Carry on with the round").clicked() {
                let _ = feed.input.try_send(Cmd::RoverSend(None));
                shut = true;
            }
        } else if ui.key("Wait where you are").clicked() {
            let _ = feed.input.try_send(Cmd::RoverSend(Some(s.trip.as_ref().map_or(s.room, |t| t.to))));
            shut = true;
        }
        ui.menu_button("Send it to", |ui| {
            let mut places: Vec<usize> = v.room.into_iter().collect();
            for stop in &f.salt_stops {
                for room in [stop.depot, stop.station] {
                    if !places.contains(&room) {
                        places.push(room);
                    }
                }
            }
            for room in places {
                let name = &d.rooms[room].name;
                let label = if Some(room) == v.room { format!("{name} (selected)") } else { name.clone() };
                if ui.key(label).clicked() {
                    let _ = feed.input.try_send(Cmd::RoverSend(Some(room)));
                    shut = true;
                }
            }
            ui.label(egui::RichText::new("Click a building first to send it there.").size(12.).color(FADED));
        });
    } else if !v.rover.active && !f.salt_stops.is_empty() {
        let fits = |fit: Fit| kit.has(fit);
        let hint = if fits(Fit::Feelers) && fits(Fit::Homing) {
            "It will keep itself going"
        } else {
            "It works by itself, badly: it sticks, bumps people and runs flat. Parts at the depot cure that"
        };
        if ui.key("Leave it working").on_hover_text(hint).clicked() {
            if !v.rover.exists() {
                v.rover.init(feed);
            }
            v.rover.leave(feed);
            shut = true;
        }
    }
    if let Some(s) = &f.rover_shift
        && !s.notes.is_empty()
    {
        ui.separator();
        notes(ui, feed, s, 6);
    }
    shut
}

/// The Bot rail button brings the camera to the bot at once, keeps the old
/// view for Back, and leaves a driver's own camera alone.
#[test]
fn finding_the_bot_brings_the_camera_to_it() {
    let feed = Feed::at(42, 600);
    let mut v = crate::View::default();
    let mut watch = crate::observer::Watch::default();
    Rover::find(&mut v, &mut watch);
    assert!(v.navigation.is_empty(), "no bot yet, nowhere to go");
    v.rover.alone_step(&feed, 0.);
    assert!(v.rover.exists(), "the bot stands in its bay from the first morning");
    let at = v.rover.place();
    v.atlas = true;
    watch.auto = true;
    Rover::find(&mut v, &mut watch);
    assert_eq!((v.aim, v.focus), (at, at));
    assert!(!v.atlas && !v.follow && !watch.auto);
    assert_eq!(v.navigation.len(), 1, "Back returns to where the player was");
    v.aim = Vec3::ZERO;
    v.rover.active = true;
    Rover::find(&mut v, &mut watch);
    assert_eq!(v.aim, Vec3::ZERO, "a driver keeps their own camera");
}

#[test]
fn left_working_the_bot_is_drawn_where_the_island_has_it_and_comes_back_to_hand() {
    let mut feed = Feed::at(42, 9 * 60);
    let mut r = Rover::default();
    r.start(&feed);
    r.active = false;
    let home = r.pos;
    assert!(status(&feed).is_none() && r.alone_label(&feed).is_none());
    r.leave(&feed);
    let wait = |feed: &mut Feed, what: &dyn Fn(&Feed) -> bool| {
        for _ in 0..3000 {
            feed.refresh();
            if what(feed) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the island never got there");
    };
    wait(&mut feed, &|f| f.view.rover_shift.is_some());
    r.alone_step(&feed, 0.05);
    assert!(r.pos.distance(home) < 0.5, "it starts where it was left");
    assert!(r.alone_label(&feed).is_some_and(|(_, text, _)| text.starts_with("Your bot")));
    // Let the island run until it has gone somewhere.
    feed.input.send(Cmd::Rate(60)).unwrap();
    wait(&mut feed, &|f| {
        f.view.rover_shift.as_ref().is_some_and(|s| s.bags > 0 || !s.working() || s.snags > 0)
    });
    feed.input.send(Cmd::Rate(0)).unwrap();
    let mut far: f32 = 0.;
    for _ in 0..400 {
        feed.refresh();
        r.alone_step(&feed, 0.05);
        far = far.max(r.pos.distance(home));
    }
    let s = feed.view.rover_shift.clone().unwrap();
    assert!(far > 5. || !s.notes.is_empty(), "it never went anywhere: {:?}", s.notes);
    assert!(r.clear(r.pos) || !s.working(), "left inside a wall at {:?}", r.pos);
    // Taking it back keeps whatever is in the tray and where it stands.
    let (loaded, meal, at) = (feed.view.rover_loaded, feed.view.rover_meal, r.pos);
    feed.input.send(Cmd::RoverShift(None)).unwrap();
    wait(&mut feed, &|f| f.view.rover_shift.as_ref().is_some_and(|s| s.taken));
    r.alone_step(&feed, 0.05);
    r.start(&feed);
    assert_eq!((feed.view.rover_loaded, feed.view.rover_meal), (loaded, meal));
    assert!(r.pos.distance(at) < 0.01);
    feed.input.send(Cmd::RoverShiftRead).unwrap();
    wait(&mut feed, &|f| f.view.rover_shift.is_none());
}
