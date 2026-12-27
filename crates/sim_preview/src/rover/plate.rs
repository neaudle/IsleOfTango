//! A hot plate for someone who worked through a meal. The simulation owns
//! the serving, who is hungry and what they say to it. This picks the
//! kitchen, follows the person and words the run for the driver.
use super::*;
use sim_core::{OpenPot, kitchen::dish_name};

#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Job {
    pub who: usize,
    pot: OpenPot,
}

#[derive(Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Plates {
    pub job: Option<Job>,
    pub(super) offer: Option<Job>,
    heard: Option<u64>,
    line: Option<(usize, String)>,
    note: Option<String>,
    seconds: f32,
    scan_in: f32,
    asked: Vec<(usize, u64)>,
    /// How much of the plate in the tray is on the road, 0 to 1.
    pub(super) lost: f32,
    told: u8,
    last: Option<Vec3>,
    /// What the food feels, across and along the tray, in m/s².
    pub(super) slosh: Vec2,
    pub(super) drops: Vec<Drop>,
    next_drop: f32,
}

/// A spoonful that has left the plate.
#[derive(Clone, Copy)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Drop {
    pub p: Vec3,
    v: Vec3,
    /// Lying on the ground, and for how long.
    pub lain: Option<f32>,
}

/// The sideways pull an open plate holds its food against, in m/s². Rolling
/// to a stop off the throttle is just inside it; the brake, a fast corner,
/// a slope or a knock are not.
const RIM: f32 = 6.6;
/// How much of the plate goes each second for every m/s² past the rim.
const SLOP: f32 = 0.09;
/// Drops drawn at once; older ones give way.
pub(super) const DROPS: usize = 14;

/// The share of the plate lost in `dt` under a pull of `pull` m/s².
pub(super) fn slop(pull: f32, rim: f32, dt: f32) -> f32 {
    ((pull - rim).max(0.) * SLOP * dt).min(0.35)
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

impl Plates {
    /// Whether the driver has a plate errand in hand or on offer.
    pub fn engaged(&self) -> bool {
        self.job.is_some() || self.offer.is_some()
    }
}

impl Rover {
    /// Whether the tray or the next lift belongs to a plate run.
    pub(super) fn plating(&self, feed: &Feed) -> bool {
        feed.view.rover_meal.is_some() || self.plate.job.is_some()
    }

    fn town(&self, feed: &Feed, room: usize) -> bool {
        feed.view
            .salt_stops
            .first()
            .is_none_or(|s| feed.data.district(room) == feed.data.district(s.depot))
    }

    /// Where the bot can meet someone: beside them outdoors, at the door
    /// of the room they are in otherwise.
    pub(super) fn meet(&self, feed: &Feed, who: usize) -> Vec3 {
        let at = crate::location(feed, who);
        let here = ground(feed, at);
        if (here.y - at.y).abs() < 1.5 && self.clear(here) {
            here
        } else {
            dock(feed, feed.view.poses[who].room)
        }
    }

    fn within_roads(&self, feed: &Feed, who: usize) -> bool {
        let pose = &feed.view.poses[who];
        pose.voyage.is_none() && self.town(feed, pose.room)
    }

    /// The pot that makes the shortest run from here to them.
    fn job_for(&self, feed: &Feed, who: usize) -> Option<Job> {
        let to = self.meet(feed, who);
        feed.view
            .open_pots
            .iter()
            .filter(|p| self.town(feed, p.room))
            .map(|p| {
                let at = dock(feed, p.room);
                (at.distance(self.pos) + at.distance(to), *p)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.serial.cmp(&b.1.serial)))
            .map(|(_, pot)| Job { who, pot })
    }

    /// The kitchen a plate for them would come from, if any pot is open.
    pub(super) fn plate_job(&self, feed: &Feed, who: usize) -> Option<(usize, usize)> {
        self.job_for(feed, who).map(|j| (j.pot.room, j.pot.dish))
    }

    /// The board: this person's plate is the errand now.
    pub(super) fn plate_pick(&mut self, feed: &Feed, who: usize) {
        if feed.view.rover_meal.is_some() {
            if let Some(job) = self.plate.job.as_mut() {
                job.who = who;
            }
        } else if let Some(job) = self.job_for(feed, who) {
            self.plate.job = Some(job);
        }
    }

    /// Who a plate could go to, hungriest first. With one aboard and
    /// nobody calling, anyone close by can be offered it.
    pub(super) fn diners(&self, feed: &Feed) -> Vec<usize> {
        let f = &feed.view;
        let mut list: Vec<usize> = f
            .meal_calls
            .iter()
            .map(|c| c.who)
            .filter(|&who| self.within_roads(feed, who))
            .collect();
        if f.rover_meal.is_some() {
            if let Some(job) = self.plate.job
                && !list.contains(&job.who)
            {
                list.push(job.who);
            }
            let mut near: Vec<(f32, usize)> = (0..f.poses.len())
                .filter(|who| !list.contains(who))
                .filter_map(|who| Some((self.in_earshot(feed, who)?, who)))
                .collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            list.extend(near.into_iter().take(3).map(|(_, who)| who));
        }
        list
    }

    /// Tab: the salt stops, then everyone a plate could go to.
    pub(super) fn next_destination(&mut self, feed: &Feed) {
        let f = &feed.view;
        let stops = f.salt_stops.len();
        if f.rover_loaded {
            self.stop = (self.stop + 1) % stops;
            return;
        }
        let diners = self.diners(feed);
        let after = |who: Option<usize>| {
            let from = who.and_then(|w| diners.iter().position(|&d| d == w)).map_or(0, |at| at + 1);
            diners.iter().skip(from).copied()
        };
        if f.rover_meal.is_some() {
            let current = self.plate.job.map(|j| j.who);
            if let Some(who) = after(current).next().or(diners.first().copied())
                && let Some(job) = self.plate.job.as_mut()
            {
                job.who = who;
            }
            return;
        }
        match self.plate.job {
            None if self.stop + 1 < stops => self.stop += 1,
            current => {
                let who = current.map(|j| j.who);
                self.plate.job = after(who).find_map(|who| self.job_for(feed, who));
                if self.plate.job.is_none() {
                    self.stop = 0;
                }
            }
        }
    }

    /// The plate is open. What keeps the food on it is how the bot is
    /// driven: the tray's own speeding up, slowing, turning and tilting.
    pub(super) fn plate_ride(&mut self, feed: &Feed, dt: f32) {
        let now = self.velocity();
        let last = self.plate.last.replace(now).unwrap_or(now);
        for d in &mut self.plate.drops {
            match &mut d.lain {
                Some(t) => *t += dt,
                None => {
                    d.v.y -= 9.81 * dt;
                    d.p += d.v * dt;
                    let floor = ground(feed, d.p).y + 0.012;
                    if d.p.y <= floor {
                        d.p.y = floor;
                        d.lain = Some(0.);
                    }
                }
            }
        }
        self.plate.drops.retain(|d| d.lain.is_none_or(|t| t < 40.));
        let Some(meal) = feed.view.rover_meal else {
            self.plate.lost = 0.;
            self.plate.told = 0;
            self.plate.slosh = Vec2::ZERO;
            return;
        };
        self.plate.lost = self.plate.lost.max(f32::from(meal.spilt) / 100.);
        if dt <= 0. || self.spill.is_some() || self.lift.is_some() || !self.hand.idle() {
            self.plate.slosh = Vec2::ZERO;
            return;
        }
        let inv = self.body.inverse();
        let turn = |v: Vec3| {
            let l = inv * v;
            Vec2::new(l.x, l.z)
        };
        let pull = turn((now - last) / dt).clamp_length_max(400.) - turn(Vec3::NEG_Y * 9.81);
        // The food lags the tray a little, so a single jolt is a splash
        // and a held brake is a flood.
        self.plate.slosh += (pull - self.plate.slosh) * (1. - (-dt / 0.1).exp());
        let rim = if feed.view.rover_kit.has(sim_core::Fit::Rails) { RIM + 1.5 } else { RIM };
        let out = slop(self.plate.slosh.length(), rim, dt) * (1. - self.plate.lost).max(0.15);
        if out <= 0. || self.plate.lost >= 1. {
            return;
        }
        self.plate.lost = (self.plate.lost + out).min(1.);
        // It leaves the way the tray was pulled out from under it.
        self.plate.next_drop -= out;
        while self.plate.next_drop <= 0. {
            self.plate.next_drop += 0.025;
            let n = self.plate.drops.len() as f32;
            let fling = self.body * Vec3::new(-self.plate.slosh.x, 0., -self.plate.slosh.y).normalize_or_zero();
            let side = fling.cross(Vec3::Y) * ((n * 2.4).sin() * 0.5);
            if self.plate.drops.len() >= DROPS {
                self.plate.drops.remove(0);
            }
            self.plate.drops.push(Drop {
                p: self.tray() + Vec3::Y * 0.1 + fling * 0.2,
                v: now * 0.6 + (fling + side) * (0.9 + 0.3 * (n * 1.7).cos()) + Vec3::Y * 1.4,
                lain: None,
            });
        }
        let hundredths = (self.plate.lost * 100.) as u8;
        if hundredths >= self.plate.told.saturating_add(5) || hundredths == 100 && self.plate.told < 100 {
            self.plate.told = hundredths;
            let _ = feed.input.try_send(Cmd::RoverSlop(hundredths));
        }
    }

    /// How the food sits on the plate: how much is left, and the way its
    /// surface leans against the pull.
    pub(super) fn plate_surface(&self) -> (f32, Quat) {
        let s = self.plate.slosh.clamp_length_max(3.);
        let lean = Quat::from_rotation_arc(Vec3::Y, Vec3::new(s.x, 9.81, s.y).normalize());
        (1. - self.plate.lost, lean)
    }

    pub(super) fn plate_target(&self, feed: &Feed) -> Option<Vec3> {
        let job = self.plate.job?;
        Some(if feed.view.rover_meal.is_some() {
            self.meet(feed, job.who)
        } else {
            dock(feed, job.pot.room)
        })
    }

    /// A pot can be scraped clean while the bot is on its way.
    pub(super) fn plate_ready(&self, feed: &Feed) -> bool {
        feed.view.rover_meal.is_some()
            || self.plate.job.is_some_and(|j| feed.view.open_pots.iter().any(|p| p.serial == j.pot.serial))
    }

    pub(super) fn plate_finish(&mut self, feed: &Feed) {
        let Some(job) = self.plate.job else { return };
        let _ = feed.input.try_send(if feed.view.rover_meal.is_some() {
            Cmd::RoverServe(job.who)
        } else {
            Cmd::RoverPlate(job.pot.serial)
        });
    }

    pub(super) fn plate_street(&mut self, feed: &Feed, sign: Option<gestures::Sign>, dt: f32) {
        use gestures::Sign;
        let f = &feed.view;
        let name = |who: usize| first(&feed.data.people[who].name).to_string();
        self.plate.seconds -= dt;
        self.plate.scan_in -= dt;
        if self.plate.seconds <= 0. {
            self.plate.line = None;
            self.plate.note = None;
            self.plate.offer = None;
        }
        // What the last person offered a plate said to it.
        let word = &f.rover_word;
        if self.plate.heard.is_some_and(|heard| word.serial > heard) {
            self.plate.line = Some((word.who, word.text.clone()));
            self.plate.note = None;
            self.plate.seconds = 8.;
            if word.took {
                self.plate.job = None;
            }
        }
        self.plate.heard = Some(word.serial);
        if f.rover_loaded {
            self.plate.job = None;
            self.plate.offer = None;
            return;
        }
        if f.rover_meal.is_some() {
            // A plate with nobody named still needs somewhere to go.
            if self.plate.job.is_none()
                && let (Some(&who), Some(meal)) = (self.diners(feed).first(), f.rover_meal)
            {
                let pot = OpenPot {
                    serial: meal.pot,
                    room: feed.data.objects[meal.counter].room,
                    dish: meal.dish,
                    cook: meal.cook,
                    left: 0,
                };
                self.plate.job = Some(Job { who, pot });
            }
            return;
        }
        if let Some(job) = self.plate.job {
            let waiting = f.meal_calls.iter().any(|c| c.who == job.who);
            let open = f.open_pots.iter().any(|p| p.serial == job.pot.serial);
            if !waiting {
                self.plate.job = None;
                self.plate.note = Some(format!("{} has stopped to eat. No plate needed.", name(job.who)));
                self.plate.seconds = 7.;
            } else if !open && self.lift.is_none() && self.hand.idle() {
                self.plate.job = self.job_for(feed, job.who);
                self.plate.note = Some(match self.plate.job {
                    Some(next) => format!(
                        "That pot is empty now. There is {} at the {}.",
                        dish_name(&feed.data, next.pot.dish),
                        feed.data.rooms[next.pot.room].name
                    ),
                    None => format!("Every pot in town is empty. Nothing to bring {}.", name(job.who)),
                });
                self.plate.seconds = 7.;
            }
            return;
        }
        if let Some(offer) = self.plate.offer {
            if sign == Some(Sign::Nod) {
                self.plate.job = self.job_for(feed, offer.who);
                self.plate.offer = None;
                self.plate.line = None;
            } else if sign == Some(Sign::Side) {
                self.plate.offer = None;
                self.plate.line = Some((offer.who, "Never mind. I’ll manage till supper.".into()));
                self.plate.seconds = 6.;
            }
            return;
        }
        if self.plate.line.is_some()
            || !self.calls.idle()
            || self.speed.abs() >= 5.
            || self.plate.scan_in > 0.
            || !self.hand.idle()
            || self.lift.is_some()
            || self.spill.is_some()
        {
            return;
        }
        self.plate.scan_in = 0.25;
        self.ask_for_plate(feed, None);
    }

    pub(super) fn ask_for_plate(&mut self, feed: &Feed, hailed: Option<usize>) {
        let f = &feed.view;
        let minute = f.minute;
        self.plate.asked.retain(|&(_, at)| minute < at + 180);
        let caller = f
            .meal_calls
            .iter()
            .filter(|c| !self.plate.asked.iter().any(|&(who, _)| who == c.who))
            .filter(|c| self.within_roads(feed, c.who))
            .filter(|c| match hailed {
                Some(who) => c.who == who,
                None => self.in_earshot(feed, c.who).is_some(),
            })
            .find_map(|c| self.job_for(feed, c.who));
        if let Some(job) = caller {
            self.plate.asked.push((job.who, minute));
            self.plate.offer = Some(job);
            self.plate.seconds = 12.;
        }
    }

    pub(super) fn plate_caption(&self, feed: &Feed) -> Option<(usize, String)> {
        let Some(offer) = self.plate.offer else {
            return self.plate.line.clone();
        };
        let d = &feed.data;
        let call = feed.view.meal_calls.iter().find(|c| c.who == offer.who)?;
        let since = match (feed.view.minute.saturating_sub(call.since) / 60, feed.view.minute % 1440 / 60) {
            (3.., _) => "I’ve been at this for hours and not eaten.",
            (_, 4..=10) => "I never got my breakfast.",
            (_, 11..=15) => "I’ve worked straight through lunch.",
            _ => "I’ve not stopped for supper.",
        };
        Some((
            offer.who,
            format!(
                "{since} Could you fetch me some of {}’s {} from the {}?   (dip the arm: yes · swing it: no)",
                first(&d.people[offer.pot.cook].name),
                dish_name(d, offer.pot.dish),
                d.rooms[offer.pot.room].name
            ),
        ))
    }

    /// The top card: what the errand is, in one line.
    pub(super) fn plate_title(&self, feed: &Feed) -> Option<String> {
        let job = self.plate.job?;
        let d = &feed.data;
        let who = &d.people[job.who].name;
        let dish = dish_name(d, job.pot.dish);
        Some(if feed.view.rover_meal.is_some() {
            let pose = &feed.view.poses[job.who];
            let place = &d.rooms[pose.room].name;
            let door = if self.meet(feed, job.who).distance(ground(feed, crate::location(feed, job.who))) > 1. {
                " door"
            } else {
                ""
            };
            format!("Take the {dish} to {who} · {place}{door}")
        } else {
            format!("{} · {dish} for {who}", d.rooms[job.pot.room].name)
        })
    }

    pub(super) fn plate_label(&self, feed: &Feed) -> Option<String> {
        let job = self.plate.job?;
        Some(if feed.view.rover_meal.is_some() {
            feed.data.people[job.who].name.clone()
        } else {
            feed.data.rooms[job.pot.room].name.clone()
        })
    }

    /// The bottom bar: who has missed a meal, and the errand in hand.
    pub(super) fn plate_rows(&self, ui: &mut egui::Ui, feed: &Feed) {
        let f = &feed.view;
        let d = &feed.data;
        if let Some(note) = &self.plate.note {
            ui.colored_label(crate::theme::LAMP, note);
        } else if self.plate.slosh.length() > RIM && f.rover_meal.is_some() {
            let _ = d;
            ui.colored_label(crate::theme::TROUBLE, "It’s slopping over · ease off, coast to a stop, take corners slowly");
        }
    }
}

#[cfg(test)]
pub(super) fn shown(r: &Rover, feed: &Feed) -> String {
    let ctx = egui::Context::default();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1024., 640.));
    let input = egui::RawInput {
        screen_rect: Some(screen),
        ..default()
    };
    // The first pass only sizes the bottom bar.
    let _ = ctx.run(input.clone(), |ctx| hud(ctx, feed, r, |_| None));
    let output = ctx.run(input, |ctx| hud(ctx, feed, r, |_| None));
    let mut text = String::new();
    for s in &output.shapes {
        if let egui::Shape::Text(t) = &s.shape {
            text.push_str(t.galley.text());
            text.push('\n');
        }
    }
    text
}

#[test]
#[ignore = "full island"]
fn plate_run() {
    use KeyCode::*;
    // Day 2, as the ferry crew work through lunch.
    let mut sim = sim_core::Sim::new(42, sim_core::EVERYONE);
    let mut minute = 2 * 1440 + 690;
    let mut feed = loop {
        sim.advance(minute);
        let depot = sim.salt_stops()[0].depot;
        let d = &sim.state().data;
        let town = |room| d.district(room) == d.district(depot);
        if sim.meal_calls().iter().any(|c| town(c.room)) && sim.open_pots().iter().any(|p| town(p.room)) {
            break Feed::from_sim(42, sim, minute);
        }
        minute += 5;
        assert!(minute < 4 * 1440, "nobody in town missed a meal");
    };
    let mut rover = Rover::default();
    rover.start(&feed);
    let step = |r: &mut Rover, f: &Feed, key: Option<KeyCode>| {
        let mut keys = ButtonInput::default();
        if let Some(k) = key {
            keys.press(k);
        }
        assert!(r.frame(f, &keys, 0.05).translation.is_finite());
    };
    step(&mut rover, &feed, None);
    assert!(!rover.diners(&feed).is_empty(), "minute {minute}");
    for _ in 0..=feed.view.salt_stops.len() {
        if rover.plate.job.is_some() {
            break;
        }
        step(&mut rover, &feed, Some(Tab));
    }
    let job = rover.plate.job.expect("Tab reaches the plate run");
    let pot = *feed.view.open_pots.iter().find(|p| p.serial == job.pot.serial).unwrap();
    let name = feed.data.people[job.who].name.clone();
    let text = shown(&rover, &feed);
    assert!(text.contains(&format!("for {name}")), "{text}");
    assert!(text.contains(&format!("Hot plate for {name}")), "{text}");
    // Park beside wherever the errand points, as a careful driver would.
    let park = |r: &mut Rover, f: &Feed| {
        let at = r.target(f);
        r.pos = (0..16)
            .map(|i| at + Quat::from_rotation_y(i as f32 * 0.4) * Vec3::X * 1.6)
            .map(|p| ground(f, p))
            .find(|p| r.clear(*p))
            .expect("room beside the target");
        r.speed = 0.;
    };
    let wait = |f: &mut Feed, done: &dyn std::ops::Fn(&Feed) -> bool| {
        for _ in 0..500 {
            f.refresh();
            if done(f) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the island never answered");
    };
    park(&mut rover, &feed);
    assert!(shown(&rover, &feed).contains("E lift plate"));
    step(&mut rover, &feed, Some(KeyE));
    assert!(rover.lift.is_some());
    rover.complete_lift(&feed);
    wait(&mut feed, &|f| f.view.rover_meal.is_some());
    let left = feed.view.open_pots.iter().find(|p| p.serial == pot.serial).map_or(0, |p| p.left);
    assert_eq!(left + 1, pot.left, "a real serving left the pot");
    step(&mut rover, &feed, None);
    assert!(shown(&rover, &feed).contains(&format!("to {name}")));
    assert_eq!(rover.target(&feed), rover.meet(&feed, job.who));
    park(&mut rover, &feed);
    assert!(shown(&rover, &feed).contains("E offer the plate"));
    // By hand this time: out of the tray and held up to them.
    let to = rover.target(&feed) - rover.pos;
    rover.yaw = (-to.x).atan2(-to.z);
    for _ in 0..30 {
        step(&mut rover, &feed, Some(KeyR));
    }
    for _ in 0..30 {
        rover.point_at(rover.tray(), false, false);
        step(&mut rover, &feed, None);
    }
    rover.point_at(rover.tray(), true, false);
    step(&mut rover, &feed, None);
    assert!(rover.hand.carrying());
    let hands = rover.target(&feed) + Vec3::Y * 0.9;
    for _ in 0..50 {
        rover.point_at(hands, false, false);
        step(&mut rover, &feed, None);
    }
    assert_eq!(rover.drop_spot(&feed), Some("hand it over"));
    assert!(shown(&rover, &feed).contains("Right-click to hand it over"));
    rover.point_at(hands, false, true);
    step(&mut rover, &feed, None);
    assert!(rover.hand.sent.is_some() && rover.hand.fall.is_none());
    wait(&mut feed, &|f| f.view.rover_word.serial > 0);
    step(&mut rover, &feed, None);
    let (who, line) = rover.caption(&feed).expect("they answer the bot");
    assert_eq!(who, job.who);
    assert!(feed.view.rover_word.took, "{line}");
    assert!(feed.view.rover_meal.is_none() && rover.plate.job.is_none());
    assert_eq!(feed.view.rover_meals.len(), 1);
    assert_eq!(feed.view.rover_meals[0].who, job.who);
    assert_eq!(feed.view.rover_deliveries, 1);
    assert_eq!(feed.view.poses[job.who].act, sim_core::Act::Eat);
    println!("{minute}: {name}: {line}");
}
