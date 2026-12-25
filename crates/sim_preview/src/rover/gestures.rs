//! The driver can catch someone's eye before they are close enough to
//! call out on their own. A wave never accepts work on the driver's behalf.
use super::*;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sign {
    Wave,
    Nod,
    Shake,
}

#[derive(Default)]
pub(super) struct Signals {
    motion: Option<(Sign, f32)>,
    reply: Option<(usize, f32)>,
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Sign {
    fn offset(self, t: f32) -> Vec3 {
        let beat = (TAU * 2. * t).sin();
        let lift = ease(t * 4.) * ease((1. - t) * 4.);
        lift * match self {
            Self::Wave => Vec3::new(0.43 * beat, 0.73 - 0.1 * beat * beat, -0.24),
            Self::Nod => Vec3::new(0., 0.34 + 0.24 * beat, -0.42 + 0.1 * beat),
            Self::Shake => Vec3::new(0.39 * beat, 0.27, -0.42),
        }
    }
}

impl Rover {
    fn pedestrian(&self, feed: &Feed, who: usize) -> bool {
        feed.data.people[who].machine.is_none()
            && self.street_distance(feed, who).is_some_and(|sq| sq <= 14. * 14.)
            && crate::road_rides::rider(feed, who).is_none()
            && crate::services::rider_pose(feed, who).is_none()
            && self.stagger(who).is_none()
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
            "I’d shake your hand, but I need all my fingers.".into()
        } else {
            match f.minute % 1440 / 60 {
                5..=11 => "Morning, little one.",
                12..=17 => "Afternoon! How’s the traffic?",
                18..=22 => "Evening! Doing the late shift too?",
                _ => "Can’t sleep either?",
            }.into()
        }
    }

    pub(super) fn signals_step(&mut self, feed: &Feed, keys: &ButtonInput<KeyCode>, dt: f32) {
        if self.arm.is_some() || self.lift.is_some() || self.pull.is_some()
            || feed.view.rover_bench.is_some() || feed.view.rover_grounded.is_some() {
            self.signals = Signals::default();
            return;
        }
        if let Some((who, t)) = self.signals.reply {
            self.signals.reply = (t + dt < 2.2 && self.pedestrian(feed, who)).then_some((who, t + dt));
        }
        if let Some((sign, t)) = self.signals.motion {
            let t = t + dt / if sign == Sign::Wave { 1.5 } else { 1.05 };
            self.signals.motion = (t < 1.).then_some((sign, t));
        }
        let offer = self.salt_offer() || self.plate.offer.is_some();
        if offer && keys.just_pressed(KeyCode::KeyY) {
            self.signals.motion = Some((Sign::Nod, 0.));
        } else if offer && keys.just_pressed(KeyCode::KeyN) {
            self.signals.motion = Some((Sign::Shake, 0.));
        } else if keys.just_pressed(KeyCode::KeyH) && self.signals.motion.is_none() {
            self.signals.motion = Some((Sign::Wave, 0.));
            if self.speed.abs() < 5. && let Some(who) = self.audience(feed) {
                self.signals.reply = Some((who, 0.));
                self.hail(feed, who);
            }
        }
    }

    pub(super) fn signal_offset(&self) -> Vec3 {
        self.signals.motion.filter(|_| self.active)
            .map_or(Vec3::ZERO, |(sign,t)| sign.offset(t))
    }

    pub fn wave_back(&self, who: usize) -> Option<(Vec3, f32, f32)> {
        let (id, t) = self.signals.reply?;
        if !self.active || who != id || t < 0.32 { return None; }
        let weight = ease((t - 0.32) * 2.5) * ease((2.2 - t) * 2.5);
        Some((self.pos, weight, (TAU * 1.6 * t).sin()))
    }

    pub(super) fn signal_hint(&self, ui: &mut egui::Ui, feed: &Feed) {
        if self.lift.is_some() || feed.view.rover_bench.is_some() || feed.view.rover_grounded.is_some() {
            return;
        }
        if self.salt_offer() || self.plate.offer.is_some() {
            ui.label("Y nod to accept   N shake to pass");
        } else if self.speed.abs() < 5. {
            ui.label("H wave to someone ahead");
        }
    }
}

#[test]
fn signs_are_distinct_and_stow_at_both_ends() {
    for sign in [Sign::Wave, Sign::Shake, Sign::Nod] {
        assert_eq!(sign.offset(0.), Vec3::ZERO);
        assert_eq!(sign.offset(1.), Vec3::ZERO);
        let a = sign.offset(0.375);
        let b = sign.offset(0.625);
        if sign == Sign::Nod {
            assert!(b.y - a.y > 0.45 && a.x == b.x);
        } else {
            assert!(b.x - a.x > 0.7 && (a.y - b.y).abs() < 0.01);
        }
    }
    assert!(Sign::Wave.offset(0.5).y > Sign::Shake.offset(0.5).y + 0.4);
}

#[test]
#[ignore = "full island"]
fn hail_from_across_the_street() {
    use KeyCode::*;
    let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), 5060);
    let mut r = Rover::default();
    r.start(&feed);
    let press = |r: &mut Rover, key| {
        let mut keys = ButtonInput::default();
        keys.press(key);
        r.frame(&feed, &keys, 0.05);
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
    press(&mut pass, KeyH);
    press(&mut pass, KeyN);
    assert!(matches!(pass.signals.motion, Some((Sign::Shake, _))));
    assert!(!pass.salt_offer());
    assert!(pass.calls.request(&feed, pass.stop).is_none());

    press(&mut r, KeyH);
    assert_eq!(r.caption(&feed).unwrap().0, who);
    assert!(r.salt_offer());
    assert!(r.calls.request(&feed, r.stop).is_none());
    assert!(r.wave_back(who).is_none());
    for _ in 0..16 {
        r.frame(&feed, &ButtonInput::default(), 0.05);
    }
    assert!(r.wave_back(who).unwrap().1 > 0.9);
    assert!(r.signal_offset().y > 0.45);
    press(&mut r, KeyY);
    assert_eq!(r.calls.request(&feed, r.stop).unwrap().who, who);
    assert!(matches!(r.signals.motion, Some((Sign::Nod, _))));
    for _ in 0..32 {
        r.frame(&feed, &ButtonInput::default(), 0.05);
    }
    press(&mut r, KeyH);
    assert_eq!(r.calls.request(&feed, r.stop).unwrap().who, who);
    press(&mut r, KeyF);
    press(&mut r, KeyH);
    assert!(r.pull.is_some());
    assert!(r.signals.motion.is_none());
}
