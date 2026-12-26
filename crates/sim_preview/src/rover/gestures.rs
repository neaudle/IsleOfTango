//! The bot has no voice and no gesture keys: it says things by what its arm
//! does. The driver can catch someone's eye before they are close enough to
//! call out on their own. A wave never accepts work on the driver's behalf.
use super::*;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Sign {
    /// The claw swung from side to side: a wave, or a no to a question.
    Side,
    /// The claw dipped and rose: a yes.
    Nod,
}

#[derive(Default)]
pub(super) struct Signals {
    pub(super) reply: Option<(usize, f32)>,
}

/// How far the claw must come back before it counts as having turned.
const SWING: f32 = 0.18;
/// Three turns within this long is a sign and not a wobble.
const SPAN: f32 = 1.6;

#[derive(Default)]
struct Axis {
    from: Option<f32>,
    way: f32,
    turns: Vec<f32>,
}

impl Axis {
    fn read(&mut self, v: f32, now: f32) {
        let from = *self.from.get_or_insert(v);
        if self.way == 0. {
            if (v - from).abs() > SWING {
                self.way = (v - from).signum();
                self.from = Some(v);
            }
        } else if (v - from) * self.way > 0. {
            self.from = Some(v);
        } else if (from - v) * self.way > SWING {
            self.way = -self.way;
            self.from = Some(v);
            self.turns.push(now);
        }
        self.turns.retain(|t| now - t < SPAN);
    }
}

/// Reads signs out of what the arm is really doing.
#[derive(Default)]
pub(super) struct Strokes {
    side: Axis,
    rise: Axis,
    clock: f32,
    rest: f32,
}

impl Strokes {
    /// `tip` is the claw in the body's frame.
    pub fn read(&mut self, tip: Vec3, dt: f32) -> Option<Sign> {
        self.clock += dt;
        if self.clock < self.rest {
            return None;
        }
        self.side.read(tip.x, self.clock);
        // Up the screen is up or away, whichever the arm has room for.
        self.rise.read(tip.y - tip.z, self.clock);
        let sign = match (self.side.turns.len(), self.rise.turns.len()) {
            (3.., 0 | 1) => Sign::Side,
            (0 | 1, 3..) => Sign::Nod,
            _ => return None,
        };
        *self = Self {
            clock: self.clock,
            rest: self.clock + 0.9,
            ..default()
        };
        Some(sign)
    }
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Rover {
    pub(super) fn pedestrian(&self, feed: &Feed, who: usize) -> bool {
        feed.data.people[who].machine.is_none()
            && self.street_distance(feed, who).is_some_and(|sq| sq <= 14. * 14.)
            && crate::road_rides::rider(feed, who).is_none()
            && crate::services::rider_pose(feed, who).is_none()
            && !crate::tumble::busy(feed, who)
    }

    fn audience(&self, feed: &Feed) -> Option<usize> {
        let ahead = Quat::from_rotation_y(self.yaw) * Vec3::NEG_Z;
        let cars = knock::cars(feed);
        (0..feed.view.poses.len()).filter(|&i| self.pedestrian(feed, i))
            .filter_map(|i| {
                let at = crate::location(feed, i);
                let delta = (at - self.pos).with_y(0.);
                let alignment = delta.normalize_or_zero().dot(ahead);
                if alignment < 0.8 { return None; }
                let clear = |boxes: &[scene::Footprint]| {
                    let pieces = scene::outside_rooms(self.pos, at, boxes, 0.);
                    matches!(pieces.as_slice(), [(a,b)] if *a == self.pos && *b == at)
                };
                (clear(&self.walls) && clear(&cars)).then_some((delta.length() + 24. * (1. - alignment), i))
            })
            .min_by(|a,b| a.0.total_cmp(&b.0))
            .map(|(_,i)| i)
    }

    pub(super) fn greeting(&self, feed: &Feed, who: usize) -> String {
        let f = &feed.view;
        let p = &feed.data.people[who];
        if f.rover_bell.is_some_and(|b| b.by == who) {
            "I heard you coming. That bell’s staying on.".into()
        } else if let Some(m) = f.rover_meals.iter().find(|m| m.who == who) {
            if m.cook == who {
                return "Fancy that. I make lunch and you bring it back to me.".into();
            }
            let cook = &feed.data.people[m.cook].name;
            format!("Oh, hello! Did you tell {} how good that {} was?",
                cook.split_whitespace().next().unwrap_or(cook), sim_core::kitchen::dish_name(&feed.data, m.dish))
        } else if let Some(r) = f.rover_favors.iter().find(|r| r.who == who) {
            if feed.data.rooms[r.station].key == "bay-kelp-shed" {
                "Still got my bit of kelp back there?".into()
            } else {
                "I’d know that little fish anywhere.".into()
            }
        } else if f.rover_dents >= sim_core::BENT {
            "You’re pulling to one side. Can you make it to the depot?".into()
        } else if p.age < 16 {
            "Look! It waved at me first!".into()
        } else if f.rover_loaded {
            "Mind the bag! You’ll have salt all down the road.".into()
        } else if p.social < 45 {
            "Oh. Me? Hello.".into()
        } else if feed.view.poses[who].act == sim_core::Act::Work {
            "I’d shake your claw, but I need all my fingers.".into()
        } else {
            match f.minute % 1440 / 60 {
                5..=11 => "Morning, little one.",
                12..=17 => "Afternoon! How’s the traffic?",
                18..=22 => "Evening! Doing the late shift too?",
                _ => "Can’t sleep either?",
            }.into()
        }
    }

    /// Residents answer what the arm did. With nothing asked of the bot,
    /// any sign is a hello to whoever is ahead, and is spent on that.
    pub(super) fn signals_step(&mut self, feed: &Feed, sign: Option<Sign>, dt: f32) -> Option<Sign> {
        if self.lift.is_some() || feed.view.rover_bench.is_some() || feed.view.rover_grounded.is_some() {
            self.signals = Signals::default();
            return None;
        }
        if let Some((who, t)) = self.signals.reply {
            self.signals.reply = (t + dt < 2.2 && self.pedestrian(feed, who)).then_some((who, t + dt));
        }
        let asked = self.salt_offer() || self.plate.offer.is_some();
        let calling_off = sign == Some(Sign::Side) && self.facing_caller(feed);
        if sign.is_some() && !asked && !calling_off && self.speed.abs() < 5. && let Some(who) = self.audience(feed) {
            self.signals.reply = Some((who, 0.));
            self.hail(feed, who);
            return None;
        }
        sign
    }

    pub fn wave_back(&self, who: usize) -> Option<(Vec3, f32, f32)> {
        // A wave returned, or thanks for what the bot just brought.
        let (_, t) = [self.signals.reply, self.thanking()].into_iter().flatten().find(|r| r.0 == who)?;
        if !self.active || t < 0.32 { return None; }
        let weight = ease((t - 0.32) * 2.5) * ease((2.2 - t) * 2.5);
        Some((self.pos, weight, (TAU * 1.6 * t).sin()))
    }

    pub(super) fn signal_hint(&self, ui: &mut egui::Ui, feed: &Feed) {
        if self.lift.is_some() || feed.view.rover_bench.is_some() || feed.view.rover_grounded.is_some() {
            return;
        }
        if self.salt_offer() || self.plate.offer.is_some() {
            ui.label("Answer with the arm: dip it up and down for yes, swing it side to side for no");
        } else if self.speed.abs() < 5. && self.hand.idle() {
            ui.label("Swing the arm side to side to wave at someone ahead, or at whoever asked to call a run off");
        }
    }
}

#[test]
fn the_arm_itself_makes_the_signs() {
    // The claw swung across the body, dipped, or poked out and back.
    for (axis, sign) in [(Vec3::X, Sign::Side), (Vec3::Y, Sign::Nod), (Vec3::NEG_Z, Sign::Nod)] {
        let mut strokes = Strokes::default();
        let mut seen = Vec::new();
        for i in 0..90 {
            let t = i as f32 / 60.;
            let tip = Vec3::new(0., 1., -1.) + axis * 0.3 * (TAU * 2.2 * t).sin();
            seen.extend(strokes.read(tip, 1. / 60.));
        }
        assert_eq!(seen, [sign], "along {axis}");
    }
    // Reaching for a bag and carrying it across, with a wobble, is no sign.
    let mut strokes = Strokes::default();
    for i in 0..240 {
        let t = i as f32 / 60.;
        let wobble = Vec3::X * 0.25 * (t * 9.).sin() * f32::from(t < 0.5);
        let tip = Vec3::new((t * 0.8).min(1.2), 1. - (t * 0.5).min(0.7), -1.) + wobble;
        assert_eq!(strokes.read(tip, 1. / 60.), None);
    }
    // Slow sweeps of the arm while positioning are not a wave.
    let mut strokes = Strokes::default();
    for i in 0..600 {
        let t = i as f32 / 60.;
        assert_eq!(strokes.read(Vec3::X * 0.5 * (TAU * 0.4 * t).sin(), 1. / 60.), None);
    }
}

#[test]
#[ignore = "full island"]
fn hail_from_across_the_street() {
    let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), 5060);
    let mut r = Rover::default();
    r.start(&feed);
    let press = |r: &mut Rover, sign| {
        r.cue = Some(sign);
        r.frame(&feed, &ButtonInput::default(), 0.05);
    };
    // Find a crew member with work to offer and an open approach,
    // beyond normal calling distance. Some workers stand behind trucks.
    let who = (0..feed.view.poses.len()).find(|&who| {
        let at = crate::location(&feed, who);
        r.pos = at;
        if !r.pedestrian(&feed, who) { return false; }
        r.calls = calls::Calls::default();
        r.hail(&feed, who);
        if !r.salt_offer() { return false; }
        (0..48).any(|i| {
            r.yaw = i as f32 * TAU / 48.;
            r.pos = ground(&feed, at + Quat::from_rotation_y(r.yaw) * Vec3::Z * 10.);
            r.clear(r.pos) && r.audience(&feed) == Some(who)
        })
    }).expect("someone visible across the street with a salt request");
    r.calls = calls::Calls::default();
    let at = crate::location(&feed, who);
    assert!(r.in_earshot(&feed, who).is_none());
    r.walls.push(scene::Footprint {
        centre: r.pos.lerp(at, 0.5),
        yaw: r.yaw,
        half: Vec2::splat(1.),
    });
    assert_ne!(r.audience(&feed), Some(who));
    r.walls.pop();
    let mut pass = Rover::default();
    pass.start(&feed);
    pass.pos = r.pos;
    pass.yaw = r.yaw;
    press(&mut pass, Sign::Side);
    assert!(pass.salt_offer());
    press(&mut pass, Sign::Side);
    assert!(!pass.salt_offer());
    assert!(pass.calls.request(&feed, pass.stop).is_none());

    // A real wave: the pointer swung across in front of the bot.
    let ahead = Quat::from_rotation_y(r.yaw) * Vec3::NEG_Z;
    let side = ahead.cross(Vec3::Y);
    let mut seen = Vec::new();
    for i in 0..60 {
        let swing = (TAU * 2.2 * i as f32 / 60.).sin();
        pass.point_at(pass.pos + ahead * 1.2 + side * 0.6 * swing + Vec3::Y * 1.2, false, false);
        seen.extend(pass.hand_step(&feed, &ButtonInput::default(), 1. / 60.));
    }
    assert_eq!(seen, [Sign::Side]);
    press(&mut r, Sign::Side);
    assert_eq!(r.caption(&feed).unwrap().0, who);
    assert!(r.salt_offer());
    assert!(r.calls.request(&feed, r.stop).is_none());
    assert!(r.wave_back(who).is_none());
    for _ in 0..16 {
        r.frame(&feed, &ButtonInput::default(), 0.05);
    }
    assert!(r.wave_back(who).unwrap().1 > 0.9);
    press(&mut r, Sign::Nod);
    assert_eq!(r.calls.request(&feed, r.stop).unwrap().who, who);
    for _ in 0..32 {
        r.frame(&feed, &ButtonInput::default(), 0.05);
    }
    // With a job in hand a sign is only a hello.
    press(&mut r, Sign::Nod);
    assert_eq!(r.calls.request(&feed, r.stop).unwrap().who, who);
    // From across the street a shake does not call the job off. Close by it does.
    press(&mut r, Sign::Side);
    assert_eq!(r.calls.request(&feed, r.stop).unwrap().who, who);
    r.pos = ground(&feed, at + (r.pos - at).normalize() * 3.);
    press(&mut r, Sign::Side);
    assert!(r.calls.request(&feed, r.stop).is_none());
    assert!(r.caption(&feed).unwrap().1.contains("leave it to the crew"));
}
