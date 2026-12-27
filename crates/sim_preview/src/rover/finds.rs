//! Parts fetched, not bought (`sim_core::bot_finds`, `crate::wrecks`). The
//! bot drives out over open ground to a wreck, gets the part onto its tray,
//! and has to bring it home the same way: it rides loose, it is heavy, and
//! a hard landing or a wall leaves it lying where it fell. Handed in at the
//! depot it is the bot's own, to be fitted like any other part.
//!
//! Two of them change the driving here. The start-cart bottle, plumbed to
//! blow downwards, throws the bot into the air on J; what happens after
//! that is `air`. The aircraft tyres float over soft ground and turn slowly.
use super::*;
use crate::wrecks::{self, Relic};
use sim_core::Fit;
use super::hand::{HANG, Hold};

// Half the heights in wrecks::part. The mesh origin is at the foot,
// but the jaws, flight and ground contacts all work about the centre.
fn half_height(fit: Fit) -> f32 {
    match fit {
        Fit::Bottle => 0.33,
        Fit::Balloons => 0.39,
        _ => 0.17,
    }
}

pub(super) fn radius(fit: Fit) -> f32 {
    match fit {
        Fit::Bottle => 0.14,
        Fit::Balloons => 0.27,
        _ => 0.25,
    }
}

/// How near the bot must stand to a part to get it aboard.
const NEAR: f32 = 2.4;
/// Leave space between the bumper and the load for the jaws to descend.
const BERTH: f32 = 1.6;
/// How fast the bottle throws the bot upwards, and how long it takes to
/// come back up to pressure.
const BLAST: f32 = 6.3;
const PRESSURE: f32 = 2.5;
/// The bot knows a wreck when it gets this close.
const SIGHT: f32 = 14.;

#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
enum Place {
    Aboard,
    /// Going onto the tray from here, or off it to the depot; with its starting orientation.
    Heaving(Vec3, bool, Quat, Hoist),
    /// In the air or rolling: where, and how fast.
    Loose(Vec3, Vec3),
    Lying(Vec3),
    /// Handed in.
    Shelved,
}

#[derive(Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Finds {
    /// What the driver knows of one part ahead of the island, and for how
    /// many more seconds that is to be believed over it.
    known: Option<(Fit, Place, f32)>,
    /// The part the driver has chosen to go and get.
    pub seek: Option<Fit>,
    /// Seconds until the bottle can fire again, and since it last did.
    pressure: f32,
    blast: Option<f32>,
    heard: Option<usize>,
    asked: bool,
    reported: Vec<Fit>,
    spin: Quat,
}

fn lower(fit: Fit) -> String {
    fit.name().to_lowercase()
}

impl Rover {
    /// Part reserved in the single cargo slot, on the tray or in the jaws.
    pub(super) fn find_aboard(&self, feed: &Feed) -> Option<Fit> {
        match self.finds.known {
            Some((fit, Place::Aboard, _)) => Some(fit),
            Some(_) => None,
            None => feed.view.rover_finds.aboard,
        }
    }

    /// The tray is spoken for, or about to be.
    pub(super) fn find_busy(&self, feed: &Feed) -> bool {
        self.find_aboard(feed).is_some() || matches!(self.finds.known, Some((_, Place::Heaving(..), _)))
    }

    pub(super) fn find_heaving(&self) -> bool {
        matches!(self.finds.known, Some((_, Place::Heaving(..), _)))
    }

    /// Where a part is in the world and how it is turned, if it is anywhere
    /// to be seen.
    pub(crate) fn find_at(&self, feed: &Feed, fit: Fit) -> Option<(Vec3, Quat)> {
        let finds = &feed.view.rover_finds;
        let half = half_height(fit);
        if let Some(Hold::Find { turn, start, .. }) = self.hand.hold
            && self.find_aboard(feed) == Some(fit)
        {
            let center = self.claw() - Vec3::Y * HANG;
            let raised = ((center.y - start) / (half + 0.12)).clamp(0., 1.);
            let rot = turn.slerp(self.body, raised);
            return Some((center - rot * Vec3::Y * half, rot));
        }
        let stowed = || (self.tray() - self.body * Vec3::Y * 0.1, self.body);
        let lying = |at: Vec3| {
            let rot = Quat::from_rotation_y(at.x * 0.7) * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
            (at + Vec3::Y * radius(fit) - rot * Vec3::Y * half, rot)
        };
        if let Some((known, place, _)) = self.finds.known
            && known == fit
        {
            return match place {
                Place::Aboard => Some(stowed()),
                Place::Heaving(at, home, rot, motion) => {
                    let from = if home { stowed().0 + self.body * Vec3::Y * half } else { at };
                    let turn = rot.slerp(self.body, motion.turn(self, from));
                    Some((motion.cargo(self, from) - turn * Vec3::Y * half, turn))
                }
                Place::Loose(at, _) => Some((at - self.finds.spin * Vec3::Y * half, self.finds.spin)),
                Place::Lying(at) => Some(lying(at)),
                Place::Shelved => None,
            };
        }
        if finds.hauled(fit) {
            return None;
        }
        if finds.aboard == Some(fit) {
            return Some(stowed());
        }
        if let Some([x, z]) = finds.lies(fit) {
            return Some(lying(ground(feed, Vec3::new(x as f32, 0., z as f32))));
        }
        wrecks::site(feed, fit).map(|w| wrecks::rest(feed, &w))
    }

    /// The spot on the ground a part can be taken from.
    fn find_spot(&self, feed: &Feed, fit: Fit) -> Option<Vec3> {
        if self.find_aboard(feed) == Some(fit) {
            return None;
        }
        self.find_at(feed, fit).map(|(foot, rot)| ground(feed, foot + rot * Vec3::Y * half_height(fit)))
    }

    /// A part lying within reach of a bot with an empty tray.
    fn find_reach(&self, feed: &Feed) -> Option<(Fit, Vec3)> {
        if self.find_busy(feed) || self.finds.known.is_some_and(|k| matches!(k.1, Place::Loose(..))) {
            return None;
        }
        Fit::FOUND
            .into_iter()
            .filter_map(|fit| Some((fit, self.find_spot(feed, fit)?)))
            .filter(|(_, at)| at.distance(self.pos) <= NEAR)
            .min_by(|a, b| a.1.distance(self.pos).total_cmp(&b.1.distance(self.pos)))
    }

    fn find_home(&self) -> Vec3 {
        self.bumps.home.map_or(self.depot_pad, |(home, _)| home)
    }

    /// Where a find sends the bot: home with one aboard, else out to the
    /// one it is after.
    pub(super) fn find_target(&self, feed: &Feed) -> Option<Vec3> {
        if self.find_aboard(feed).is_some() {
            return Some(self.find_home());
        }
        if let Some((_, Place::Loose(at, _) | Place::Lying(at), _)) = self.finds.known {
            return Some(ground(feed, at));
        }
        self.find_spot(feed, self.finds.seek?)
    }

    /// A way the wheels will hold between the depot and the wreck in hand.
    pub(super) fn find_way(&self, feed: &Feed) -> &'static [Vec3] {
        match self.find_aboard(feed).or(self.finds.seek) {
            Some(fit) if !feed.view.rover_finds.hauled(fit) => wrecks::way(feed, fit),
            _ => &[],
        }
    }

    /// The driver chose a part off the board.
    pub(super) fn find_pick(&mut self, feed: &Feed, fit: Fit) {
        if !feed.view.rover_finds.hauled(fit) {
            self.finds.seek = Some(fit);
        }
    }

    fn shelve(&mut self, feed: &Feed, fit: Fit) -> bool {
        if feed.input.try_send(Cmd::RoverFindHome).is_err() { return false; }
        let who = feed.view.rover_mechanic.map(|w| {
            feed.data.people[w].name.split(' ').next().unwrap_or("Someone").to_string()
        });
        self.gear_flash(match who {
            Some(who) => format!("{who} took the {} in · P for parts, to have it fitted", lower(fit)),
            None => format!(
                "Nobody in · the {} is on the depot shelf with your name on · it needs hands to fit",
                lower(fit)
            ),
        });
        self.finds.seek = None;
        true
    }

    fn grippable(&self, feed: &Feed) -> Option<(Fit, Vec3, Quat)> {
        if !self.hand.idle() || self.assisting() || feed.view.rover_loaded
            || feed.view.rover_meal.is_some() || self.spill.is_some()
        {
            return None;
        }
        let fit = self.find_aboard(feed).or_else(|| self.find_reach(feed).map(|pair| pair.0))?;
        let (foot, rot) = self.find_at(feed, fit)?;
        Some((fit, foot + rot * Vec3::Y * half_height(fit), rot))
    }

    pub(super) fn find_aim(&self, feed: &Feed) -> Option<Vec3> {
        self.grippable(feed).map(|(_, center, _)| center)
    }

    fn between_jaws(&self, feed: &Feed) -> Option<(Fit, Vec3, Quat)> {
        self.grippable(feed).filter(|&(_, center, _)| self.claw().distance(center + Vec3::Y * HANG) < 0.25)
    }

    pub(super) fn find_in_jaws(&self, feed: &Feed) -> bool {
        self.between_jaws(feed).is_some()
    }

    pub(super) fn find_grip(&mut self, feed: &Feed) -> bool {
        let Some((fit, center, turn)) = self.between_jaws(feed) else { return false };
        // Reserve the one cargo slot from the moment the jaws close.
        if self.find_aboard(feed).is_none() && feed.input.try_send(Cmd::RoverFindLift(fit)).is_err() {
            return false;
        }
        self.finds.known = Some((fit, Place::Aboard, 10.));
        self.finds.seek = Some(fit);
        self.hand.hold = Some(Hold::Find { half: half_height(fit), turn, start: center.y });
        true
    }

    fn over_tray(&self, center: Vec3) -> bool {
        let gap = self.body.inverse() * (center - self.tray());
        gap.x.abs() < 0.36 && gap.z.abs() < 0.42
    }

    fn handing_in(&self) -> bool {
        let center = self.claw() - Vec3::Y * HANG;
        !self.over_tray(center) && self.at_bay() && (center - self.depot_pad).xz().length() < hand::PAD
    }

    pub(super) fn find_drop_spot(&self) -> Option<&'static str> {
        let center = self.claw() - Vec3::Y * HANG;
        if self.over_tray(center) {
            Some("set it in the tray")
        } else if self.handing_in() {
            Some("hand it in")
        } else {
            None
        }
    }

    pub(super) fn release_find(&mut self, feed: &Feed) {
        let Some(fit) = self.find_aboard(feed) else { return };
        if self.handing_in() {
            if !self.shelve(feed, fit) {
                self.hand.shut = true;
                return;
            }
            self.finds.known = Some((fit, Place::Shelved, 10.));
        } else {
            self.cast_find(feed, fit, self.hand.swing.clamp_length_max(7.));
        }
        self.hand.hold = None;
    }

    fn cast_find(&mut self, feed: &Feed, fit: Fit, velocity: Vec3) {
        let (foot, turn) = self.find_at(feed, fit).unwrap();
        self.finds.spin = turn;
        let center = foot + turn * Vec3::Y * half_height(fit);
        self.finds.known = Some((fit, Place::Loose(center, velocity), 0.));
        self.finds.seek = Some(fit);
    }

    /// E: take the part beside the bot, or hand in the one aboard.
    pub(super) fn find_key(&mut self, feed: &Feed) -> bool {
        if self.velocity().length() >= 0.5 || !self.hand.idle() || self.find_heaving() || self.flying() {
            return false;
        }
        if let Some(fit) = self.find_aboard(feed) {
            if !self.at_bay() {
                return false;
            }
            self.set_velocity(Vec3::ZERO);
            let to = self.depot_pad + Vec3::Y * (0.12 + half_height(fit));
            if !self.claw_can_reach(to) { return true; }
            self.finds.known = Some((fit, Place::Heaving(to, true, self.body, default()), 0.));
            return true;
        }
        if feed.view.rover_loaded || feed.view.rover_meal.is_some() || self.spill.is_some() {
            return false;
        }
        let Some((fit, _)) = self.find_reach(feed) else { return false };
        let Some((foot, rot)) = self.find_at(feed, fit) else { return false };
        let at = foot + rot * Vec3::Y * half_height(fit);
        if !self.claw_can_reach(at) { return true; }
        self.set_velocity(Vec3::ZERO);
        self.finds.known = Some((fit, Place::Heaving(at, false, rot, default()), 0.));
        true
    }

    /// The load leaves the tray: a wall, or a landing it did not like.
    pub(super) fn find_shed(&mut self, feed: &Feed, out: Vec3, kick: f32) -> bool {
        let Some(fit) = self.find_aboard(feed) else { return false };
        let drive = self.heading() * self.speed * 0.5;
        let held = matches!(self.hand.hold, Some(Hold::Find { .. }));
        self.cast_find(feed, fit, if held { self.hand.swing } else { drive } + out * kick + Vec3::Y * 2.2);
        if held {
            self.hand.hold = None;
            self.hand.shut = false;
        }
        true
    }

    /// J: the bottle fires.
    fn find_blast(&mut self, feed: &Feed) -> bool {
        let kit = &feed.view.rover_kit;
        if !kit.has(Fit::Bottle)
            || self.finds.pressure > 0.
            || self.flying()
            || kit.charge < sim_core::HOP
            || kit.fitting.is_some()
            || self.lift.is_some()
            || self.find_heaving()
        {
            return false;
        }
        self.finds.pressure = PRESSURE;
        self.finds.blast = Some(0.);
        let _ = feed.input.try_send(Cmd::RoverHop);
        self.air_kick(BLAST);
        self.turn_heads(self.pos);
        true
    }

    /// The disc of blown dust under it: how wide, if it is still there.
    pub(super) fn find_puff(&self) -> Option<f32> {
        self.finds.blast.map(|t| 0.5 + t * 6.)
    }

    /// The bot's eye on the dark: the searchlight is fitted.
    pub(crate) fn find_beam(&self, feed: &Feed) -> Option<(Vec3, Quat)> {
        (self.initialized && feed.view.rover_kit.has(Fit::Searchlight))
            .then(|| (self.seat() + self.body * Vec3::new(0.3, 0.98, -0.3), self.body * Quat::from_rotation_x(-0.2)))
    }

    /// The fat tyres are on: soft ground is no drag, and it turns slowly.
    pub(super) fn find_floats(&self, feed: &Feed) -> bool {
        feed.view.rover_kit.has(Fit::Balloons)
    }

    pub(super) fn finds_step(&mut self, feed: &Feed, keys: &ButtonInput<KeyCode>, dt: f32) {
        let view = &feed.view.rover_finds;
        // Depot talk, the first time the wheel is taken.
        if !self.finds.asked {
            self.finds.asked = true;
            let _ = feed.input.try_send(Cmd::RoverHearsay);
        }
        if let (Some(seen), Some(h)) = (self.finds.heard, view.heard.last())
            && view.heard.len() > seen
        {
            let who = h.from.map_or("Depot talk".to_string(), |w| {
                feed.data.people[w].name.split(' ').next().unwrap_or("Someone").to_string()
            });
            self.gear_flash(format!("{who}: “{}” · Fetch the {} is on the board", h.fit.rumour(), lower(h.fit)));
        }
        self.finds.heard = Some(view.heard.len());
        if self.finds.seek.is_some_and(|fit| view.hauled(fit)) {
            self.finds.seek = None;
        }
        self.finds.pressure = (self.finds.pressure - dt).max(0.);
        if let Some(t) = &mut self.finds.blast {
            *t += dt;
            if *t > 0.4 {
                self.finds.blast = None;
            }
        }
        if keys.just_pressed(KeyCode::KeyJ) {
            self.find_blast(feed);
        }
        // Coming on a wreck: the bot has seen it now, told of it or not.
        for w in wrecks::sites(feed) {
            if !view.seen.contains(&w.fit) && !view.hauled(w.fit)
                && w.at.distance(self.pos) < SIGHT
                && !self.finds.reported.contains(&w.fit)
                && feed.input.try_send(Cmd::RoverFindSeen(w.fit)).is_ok()
            {
                // Do not fill the input queue with the same sighting while
                // waiting for the island to count the pickup.
                self.finds.reported.push(w.fit);
                if !view.heard(w.fit) {
                    self.gear_flash(format!(
                        "Nobody told you about this: {} · the {} is still here",
                        w.fit.wreck(),
                        lower(w.fit)
                    ));
                }
            }
        }
        let Some((fit, place, trust)) = self.finds.known else { return };
        let next = match place {
            Place::Heaving(at, home, rot, mut motion) => {
                self.set_velocity(Vec3::ZERO);
                let tray = self.tray() + self.body * Vec3::Y * (half_height(fit) - 0.1);
                let (from, to) = if home { (tray, at) } else { (at, tray) };
                if !motion.step(self, from, to, knock::LOAD, dt) {
                    Some((Place::Heaving(at, home, rot, motion), 0.))
                } else if home {
                    if !self.shelve(feed, fit) { return; }
                    Some((Place::Shelved, 10.))
                } else {
                    if feed.input.try_send(Cmd::RoverFindLift(fit)).is_err() { return; }
                    self.gear_flash(format!("The {} is aboard · it rides loose · low range (X) is the careful way home", lower(fit)));
                    Some((Place::Aboard, 10.))
                }
            }
            Place::Loose(mut p, mut v) => {
                let steps = (dt * 120.).ceil().max(1.) as usize;
                let h = dt / steps as f32;
                let mut rest = false;
                for _ in 0..steps {
                    v.y -= 9.81 * h;
                    let mut next = p + v * h;
                    let rel = self.body.inverse() * (next - self.tray());
                    if self.over_tray(next) && rel.y <= half_height(fit) - 0.1 && rel.y > -0.22
                        && (v - self.velocity()).dot(self.body * Vec3::Y) <= 0.
                    {
                        self.finds.known = Some((fit, Place::Aboard, 10.));
                        return;
                    }
                    self.finds.spin = Quat::from_scaled_axis(Vec3::Y.cross(v) * (h * 1.6)) * self.finds.spin;
                    let gap = (next - self.pos).with_y(0.);
                    let bumper = 0.55 + radius(fit);
                    if rel.y < -0.1 && gap.length() < bumper {
                        let n = gap.normalize_or(Vec3::X);
                        next += n * (bumper - gap.length());
                        hand::loose::rebound(&mut v, n, self.velocity(), 0.25);
                    }
                    if !self.clear(ground(feed, next)) {
                        // A wall or the tide line sends it back.
                        v = Vec3::new(-v.x * 0.3, v.y, -v.z * 0.3);
                        // A manual release can start over forbidden ground.
                        // Back out towards the wheels until the part can fall.
                        next = p.with_y(next.y);
                        if !self.clear(ground(feed, p)) {
                            next += (self.pos - p).with_y(0.).normalize_or_zero() * (h * 3.);
                            next.y = next.y.max(ground(feed, next).y + radius(fit) + 0.01);
                        }
                    }
                    let floor = ground(feed, next).y + radius(fit);
                    if next.y <= floor {
                        next.y = floor;
                        let n = hand::loose::floor_normal(feed, next);
                        rest |= hand::loose::skid(&mut v, n);
                        // Heavy iron does not bounce far.
                        v *= 0.985;
                    }
                    p = next;
                    if rest {
                        break;
                    }
                }
                if rest || p.y < crate::water::LEVEL - 1. {
                    let at = ground(feed, p);
                    if feed.input.try_send(Cmd::RoverFindDrop([f64::from(at.x), f64::from(at.z)])).is_err() {
                        return;
                    }
                    self.gear_flash(format!("{} on the ground · grip it or press E", lower(fit)));
                    Some((Place::Lying(at), 10.))
                } else {
                    Some((Place::Loose(p, v), 0.))
                }
            }
            // Believed until the island says the same, or has had long
            // enough to.
            settled => {
                let agreed = match settled {
                    Place::Aboard => view.aboard == Some(fit),
                    Place::Lying(_) => view.lies(fit).is_some(),
                    _ => view.hauled(fit),
                };
                (!agreed && trust - dt > 0.).then_some((settled, trust - dt))
            }
        };
        self.finds.known = next.map(|(place, trust)| (fit, place, trust));
    }

    /// The line about a find, ahead of the salt.
    pub(super) fn find_instruction(&self, feed: &Feed, forecast: Option<&braking::Runout>) -> Option<String> {
        if matches!(self.hand.hold, Some(Hold::Find { .. })) {
            return Some(match self.find_drop_spot() {
                Some(action) => format!("Right-click to {action}"),
                None => "Swing over the tray · right-click lets go, even in midair".into(),
            });
        }
        let still = self.velocity().length() < 0.5;
        match self.finds.known {
            Some((fit, Place::Heaving(_, home, ..), _)) => {
                return Some(if home {
                    format!("Handing in the {}…", lower(fit))
                } else {
                    format!("Getting the {} onto the tray…", lower(fit))
                });
            }
            Some((fit, Place::Loose(at, _), _)) => {
                return Some(if self.over_tray(at) {
                    format!("Setting down the {}…", lower(fit))
                } else {
                    format!("Watch where the {} lands", lower(fit))
                });
            }
            _ => {}
        }
        if let Some(fit) = self.find_aboard(feed) {
            return Some(if self.at_bay() {
                format!("E hand in the {} · or left-click to lift it to the orange pad", lower(fit))
            } else if self.find_home().distance(self.pos) < REACH + 4. && !still {
                "Hold Space to stop at the bay".into()
            } else if self.slipping {
                "Too steep with this aboard · go round".into()
            } else {
                format!("Take the {} home · it comes off on a hard landing", lower(fit))
            });
        }
        if let Some(stop) = forecast
            && let Some(at) = self.find_target(feed)
            && (stop.end - at).xz().length() <= BERTH + 0.4
        {
            return Some("Space to brake · leave room for the claw".into());
        }
        if let Some((fit, _)) = self.find_reach(feed) {
            return Some(if self.find_in_jaws(feed) {
                format!("Left-click to grip the {}", lower(fit))
            } else if !still {
                "Hold Space to stop".into()
            } else if feed.view.rover_loaded || feed.view.rover_meal.is_some() || self.spill.is_some() {
                format!("The {} · the tray is full, deliver that first", lower(fit))
            } else if let Some(issue) = self.find_aim(feed).and_then(|at| self.reach_issue(at)) {
                issue.into()
            } else {
                format!("E take the {} · or aim the claw and left-click", lower(fit))
            });
        }
        let fit = self.finds.seek?;
        let w = wrecks::site(feed, fit)?;
        let far = self.find_spot(feed, fit)?.distance(self.pos);
        if self.slipping {
            return Some("Wheels slipping · there is a gentler way round".into());
        }
        Some(if far > 40. {
            format!("No road goes to {} · the dashes on the plan are one way the wheels will hold", w.fit.wreck())
        } else {
            format!("{} · pull up beside the {}", capital(w.fit.wreck()), lower(fit))
        })
    }

    /// The heading on the card while a find is the errand.
    pub(super) fn find_title(&self, feed: &Feed) -> Option<String> {
        if let Some(fit) = self.find_aboard(feed) {
            return Some(format!("{} to the depot", fit.name()));
        }
        if let Some((fit, Place::Loose(..) | Place::Lying(_), _)) = self.finds.known {
            return Some(format!("{} · where it fell", fit.name()));
        }
        let fit = self.finds.seek?;
        Some(match feed.view.rover_finds.lies(fit) {
            Some(_) => format!("{} · where it fell", fit.name()),
            None => format!("{} · {}", fit.name(), fit.wreck()),
        })
    }

    /// What it is and who said so.
    pub(super) fn find_why(&self, feed: &Feed) -> Option<String> {
        let fit = self.find_aboard(feed).or(self.finds.seek)?;
        let told = feed.view.rover_finds.heard.iter().find(|h| h.fit == fit).and_then(|h| h.from);
        let (gain, _) = fit.trade();
        Some(match told {
            Some(who) => format!(
                "{} told you about it: {}. {gain}.",
                feed.data.people[who].name.split(' ').next().unwrap_or("Someone"),
                fit.relic()
            ),
            None => format!("{}. {gain}.", capital(fit.relic())),
        })
    }

    /// Rows for the board: parts the bot knows of and has not brought home.
    pub(super) fn find_rows(&self, feed: &Feed) -> Vec<board::Row> {
        let finds = &feed.view.rover_finds;
        if feed.view.rover_meal.is_some() {
            return vec![];
        }
        finds
            .wanted()
            .filter_map(|fit| {
                let aboard = self.find_aboard(feed) == Some(fit);
                let at = if aboard { self.find_home() } else { self.find_spot(feed, fit)? };
                let far = at.distance(self.pos);
                let (title, detail) = if aboard {
                    (format!("{} to the depot", fit.name()), format!("Aboard, and loose · {far:.0} m"))
                } else if finds.lies(fit).is_some() {
                    (format!("Fetch the {}", lower(fit)), format!("Lying where it came off · {far:.0} m"))
                } else {
                    (
                        format!("Fetch the {}", lower(fit)),
                        format!(
                            "In {}, off the roads · {far:.0} m straight, {:.0} from the depot by ground · nobody sells one",
                            fit.wreck(),
                            wrecks::site(feed, fit).map_or(far, |w| w.drive)
                        ),
                    )
                };
                Some(board::Row { pick: board::Pick::Find(fit), title, detail, on: aboard || self.finds.seek == Some(fit), enabled: true })
            })
            .collect()
    }

    /// The key cap for E while a find is in reach or ready to hand in.
    pub(super) fn find_cap(&self, feed: &Feed) -> Option<String> {
        if !self.hand.idle() || self.velocity().length() >= 0.5 || self.find_heaving() {
            return None;
        }
        if let Some(fit) = self.find_aboard(feed) {
            return self.at_bay().then(|| format!("Hand in the {}", lower(fit)));
        }
        if feed.view.rover_loaded || feed.view.rover_meal.is_some() || self.spill.is_some() {
            return None;
        }
        self.find_reach(feed).map(|(fit, _)| format!("Take the {}", lower(fit)))
    }

    /// The cap for J, once the bottle is on.
    pub(super) fn find_blast_cap(&self, feed: &Feed) -> Option<(String, bool)> {
        let kit = &feed.view.rover_kit;
        kit.has(Fit::Bottle).then(|| {
            if kit.charge < sim_core::HOP {
                ("Blast · cell too low".to_string(), false)
            } else if self.finds.pressure > 0. {
                ("Blast · building pressure".to_string(), false)
            } else {
                ("Blast off the ground".to_string(), !self.flying())
            }
        })
    }
}

fn capital(text: &str) -> String {
    let mut c = text.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// Put each part where it is: in its wreck, on the tray, in the air, where
/// it fell, or nowhere once it is on the depot shelf.
pub fn relics(
    v: Res<crate::View>,
    feed: Res<Feed>,
    mut parts: Query<(&Relic, &mut Transform, &mut Visibility)>,
) {
    for (&Relic(fit), mut t, mut vis) in &mut parts {
        match v.rover.find_at(&feed, fit) {
            Some((at, turn)) => {
                t.translation = at;
                t.rotation = turn;
                vis.set_if_neq(Visibility::Visible);
            }
            None => {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

/// The searchlight's beam.
#[derive(Component)]
pub struct Beam;

pub fn beam_build(mut commands: Commands) {
    commands.spawn((
        Beam,
        SpotLight {
            color: Color::srgb(1., 0.93, 0.78),
            intensity: 0.,
            range: 60.,
            radius: 0.1,
            inner_angle: 0.22,
            outer_angle: 0.42,
            shadows_enabled: false,
            ..default()
        },
        Transform::default(),
    ));
}

pub fn beam(v: Res<crate::View>, feed: Res<Feed>, mut beams: Query<(&mut Transform, &mut SpotLight), With<Beam>>) {
    let Ok((mut t, mut light)) = beams.single_mut() else { return };
    let dark = v.atmosphere && !v.atlas && crate::scene::solar_elevation(feed.view.minute) < 0.1;
    let lit = match v.rover.find_beam(&feed) {
        Some((at, turn)) if dark => {
            t.translation = at;
            t.rotation = turn;
            true
        }
        _ => false,
    };
    let wanted = if lit { 9_000_000. } else { 0. };
    if light.intensity != wanted {
        light.intensity = wanted;
    }
}

#[cfg(test)]
fn island(minute: u64) -> Feed {
    let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), minute);
    let bed = crate::roadbed::RoadBed::lay(&feed, &|x, z| crate::terrain::surface(&feed.ground, x, z));
    let _ = feed.roads.set(std::sync::Arc::new(bed));
    feed
}

#[cfg(test)]
#[track_caller]
fn wait(feed: &mut Feed, done: &dyn std::ops::Fn(&Feed) -> bool) {
    for _ in 0..800 {
        feed.refresh();
        if done(feed) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the island never answered");
}

#[cfg(test)]
fn press(key: Option<KeyCode>) -> ButtonInput<KeyCode> {
    let mut input = ButtonInput::default();
    if let Some(key) = key {
        input.press(key);
    }
    input
}

/// Drive at a point until the bot is within `near` of it, steering by the
/// keys a player has. Returns the seconds it took.
#[cfg(test)]
fn drive_to(r: &mut Rover, feed: &Feed, goal: Vec3, near: f32, limit: f32) -> Option<f32> {
    let mut t = 0.;
    while t < limit {
        let delta = goal - r.pos;
        // Brake for the mark using the same stopping distance as the
        // driver's approach cue. On wet turf the runout exceeds arm reach.
        let runout = r.runout(feed).map_or(0., |stop| stop.metres);
        if delta.xz().length() < near.max(runout + BERTH) {
            for _ in 0..90 {
                r.frame(feed, &press(Some(KeyCode::Space)), 1. / 60.);
            }
            if (goal - r.pos).xz().length() < near {
                return Some(t);
            }
            t += 1.5;
            continue;
        }
        let local = Quat::from_rotation_y(-r.yaw) * delta;
        let angle = local.x.atan2(-local.z);
        let mut keys = ButtonInput::default();
        if angle.abs() < 1.2 {
            keys.press(KeyCode::KeyW);
        }
        if angle > 0.06 {
            keys.press(KeyCode::KeyD);
        } else if angle < -0.06 {
            keys.press(KeyCode::KeyA);
        }
        r.frame(feed, &keys, 1. / 60.);
        t += 1. / 60.;
    }
    None
}

/// Drive at a mark without stopping at it.
#[cfg(test)]
fn drive_past(r: &mut Rover, feed: &Feed, goal: Vec3, near: f32, limit: f32) -> Option<f32> {
    let mut t = 0.;
    while t < limit {
        let delta = goal - r.pos;
        if delta.xz().length() < near {
            return Some(t);
        }
        let local = Quat::from_rotation_y(-r.yaw) * delta;
        let angle = local.x.atan2(-local.z);
        let mut keys = ButtonInput::default();
        if angle.abs() < 1.2 {
            keys.press(KeyCode::KeyW);
        }
        if angle > 0.06 {
            keys.press(KeyCode::KeyD);
        } else if angle < -0.06 {
            keys.press(KeyCode::KeyA);
        }
        r.frame(feed, &keys, 1. / 60.);
        t += 1. / 60.;
    }
    None
}

#[test]
#[ignore = "builds the island terrain"]
fn manual_salvage() {
    let mut feed = island(9 * 60);
    let mut r = Rover::default();
    r.start(&feed);
    for fit in Fit::FOUND {
        let w = wrecks::site(&feed, fit).unwrap();
        r.pos = ground(&feed, w.at + Vec3::Z * 1.6);
        r.yaw = 0.;
        r.speed = 0.;
        let aim = |r: &mut Rover, feed: &Feed, at: Vec3, click: bool, open: bool| {
            for frame in 0..100 {
                if frame == 99 && click {
                    assert!(r.find_in_jaws(feed), "aim {at:?}, wrist {:?}", r.claw());
                }
                r.point_at(at, click && frame == 99, open && frame == 99);
                r.frame(feed, &press((frame < 55).then_some(KeyCode::KeyR)), 1. / 60.);
            }
            println!("aim {at:?} wrist {:?} {:?}", r.claw(), r.find_instruction(feed, None));
        };
        let center = r.find_aim(&feed).unwrap();
        assert!(!r.find_in_jaws(&feed));
        aim(&mut r, &feed, center, true, false);
        assert!(!r.find_key(&feed), "the assist can't take over a manual grip");
        assert!(!r.ready(&feed), "the slot is reserved even before the island replies");
        assert!(matches!(r.hand.hold, Some(Hold::Find { .. })));
        wait(&mut feed, &|f| f.view.rover_finds.aboard == Some(fit));
        let side = ground(&feed, r.pos + Vec3::X * 1.3);
        aim(&mut r, &feed, side, false, true);
        for _ in 0..300 {
            r.frame(&feed, &press(None), 1. / 60.);
        }
        wait(&mut feed, &|f| f.view.rover_finds.lies(fit).is_some());
        let fell = r.find_aim(&feed).unwrap();
        assert!(fell.distance(center) > 0.8);
        aim(&mut r, &feed, fell, true, false);
        assert!(matches!(r.hand.hold, Some(Hold::Find { .. })));
        let tray = r.tray();
        aim(&mut r, &feed, tray, false, true);
        for _ in 0..90 {
            r.frame(&feed, &press(None), 1. / 60.);
        }
        assert!(r.hand.idle());
        assert_eq!(r.find_aboard(&feed), Some(fit));
        wait(&mut feed, &|f| f.view.rover_finds.aboard == Some(fit));
        let (home, yaw) = r.bumps.home.unwrap();
        r.pos = home;
        r.yaw = yaw;
        r.frame(&feed, &press(None), 0.016);
        let part = r.find_aim(&feed).unwrap();
        aim(&mut r, &feed, part, true, false);
        assert!(matches!(r.hand.hold, Some(Hold::Find { .. })));
        let pad = r.depot_pad;
        aim(&mut r, &feed, pad, false, true);
        wait(&mut feed, &|f| f.view.rover_finds.hauled(fit));
        assert!(feed.view.rover_kit.owned.contains(&fit));
        assert!(r.find_at(&feed, fit).is_none());
    }
}

#[test]
#[ignore = "builds the island terrain"]
fn a_part_is_fetched_dropped_fetched_again_and_handed_in() {
    let mut feed = island(9 * 60);
    let mut r = Rover::default();
    r.start(&feed);
    r.frame(&feed, &press(None), 0.016);
    wait(&mut feed, &|f| f.view.rover_finds.heard(Fit::Bottle));
    let rows = r.find_rows(&feed);
    assert_eq!(rows.len(), 1, "only the one that is talked about");
    assert!(rows[0].title.contains("start-cart bottle") && rows[0].detail.contains("start cart"), "{}", rows[0].detail);
    r.pick(&feed, board::Pick::Find(Fit::Bottle));
    let w = wrecks::site(&feed, Fit::Bottle).unwrap();
    assert!(r.target(&feed).distance(w.at) < 1., "the arrow points at the wreck");
    assert!(plate::shown(&r, &feed).contains("No road goes to the old start cart"), "{}", plate::shown(&r, &feed));
    // Beside it: one key, and the bot is heavier for it.
    r.pos = ground(&feed, w.at + Vec3::X * 1.6);
    r.speed = 0.;
    r.frame(&feed, &press(None), 0.016);
    assert!(plate::shown(&r, &feed).contains("E take the start-cart bottle"), "{}", plate::shown(&r, &feed));
    r.frame(&feed, &press(Some(KeyCode::KeyE)), 0.016);
    r.complete_lift(&feed);
    assert_eq!(r.find_aboard(&feed), Some(Fit::Bottle));
    wait(&mut feed, &|f| f.view.rover_finds.aboard == Some(Fit::Bottle));
    assert!(!r.ready(&feed), "no salt on top of it");
    assert!(plate::shown(&r, &feed).contains("Start-cart bottle to the depot"), "{}", plate::shown(&r, &feed));
    // Into a wall at speed: it goes over the front and lies there.
    r.find_shed(&feed, r.heading(), 1.8);
    for _ in 0..600 {
        r.frame(&feed, &press(None), 1. / 60.);
        if matches!(r.finds.known, Some((_, Place::Lying(_), _))) {
            break;
        }
    }
    let Some((_, Place::Lying(fell), _)) = r.finds.known else { panic!("it never came to rest: {:?}", r.finds.known) };
    assert!(fell.distance(r.pos) > 0.5 && fell.distance(r.pos) < 12., "{fell:?} from {:?}", r.pos);
    wait(&mut feed, &|f| f.view.rover_finds.lies(Fit::Bottle).is_some());
    for _ in 0..200 {
        r.frame(&feed, &press(None), 1. / 60.);
    }
    assert!(r.finds.known.is_none(), "the island's word is enough now");
    assert!(r.find_at(&feed, Fit::Bottle).unwrap().0.distance(fell) < 0.5);
    // Again, and home.
    r.pos = ground(&feed, fell + Vec3::Z * 1.5);
    r.frame(&feed, &press(Some(KeyCode::KeyE)), 0.016);
    r.complete_lift(&feed);
    wait(&mut feed, &|f| f.view.rover_finds.aboard == Some(Fit::Bottle));
    let (home, yaw) = r.bumps.home.unwrap();
    r.pos = home;
    r.yaw = yaw;
    r.speed = 0.;
    r.frame(&feed, &press(None), 0.016);
    assert!(plate::shown(&r, &feed).contains("E hand in the start-cart bottle"), "{}", plate::shown(&r, &feed));
    r.frame(&feed, &press(Some(KeyCode::KeyE)), 0.016);
    r.complete_lift(&feed);
    wait(&mut feed, &|f| f.view.rover_finds.hauled(Fit::Bottle));
    assert!(feed.view.rover_kit.owned.contains(&Fit::Bottle));
    for _ in 0..200 {
        r.frame(&feed, &press(None), 1. / 60.);
    }
    assert!(r.find_at(&feed, Fit::Bottle).is_none(), "it is on the shelf");
    assert!(r.find_rows(&feed).is_empty());
    let shelf = r.parts(&feed);
    let row = shelf.iter().find(|row| row.pick == board::Pick::Part(Fit::Bottle)).expect("it is on the parts board");
    assert!(row.title.contains("on the shelf"), "{}", row.title);
    assert!(!shelf.iter().any(|row| row.pick == board::Pick::Part(Fit::Balloons)), "nobody sells the others");
}

#[test]
#[ignore = "builds the island terrain"]
fn the_bot_can_drive_to_the_start_cart_and_back() {
    let mut feed = island(9 * 60);
    let mut r = Rover::default();
    r.start(&feed);
    let w = wrecks::site(&feed, Fit::Bottle).unwrap();
    let home = r.pos;
    // By the way the survey found, a few cells at a time.
    let way = wrecks::way(&feed, Fit::Bottle);
    let mut out = 0.;
    for (k, &mark) in way.iter().enumerate().skip(2).step_by(3) {
        out += drive_past(&mut r, &feed, mark, 5., 40.).unwrap_or_else(|| {
            panic!(
                "stuck at {:?} making for mark {k} of {} at {mark:?}, {:.0} m short of the cart, blocked {} slipping {}",
                r.pos,
                way.len(),
                r.pos.distance(w.at),
                r.blocked,
                r.slipping
            )
        });
    }
    let center = r.find_spot(&feed, Fit::Bottle).unwrap();
    out += drive_to(&mut r, &feed, center, 2.0, 60.).expect("the last few metres");
    println!("stopped {:.2} m from the part", (r.pos - center).xz().length());
    println!("out to the cart in {out:.0} s, {:.0} m as driven", w.drive);
    assert!(r.find_reach(&feed).is_some_and(|(fit, _)| fit == Fit::Bottle));
    r.frame(&feed, &press(Some(KeyCode::KeyE)), 0.016);
    r.complete_lift(&feed);
    assert_eq!(r.find_aboard(&feed), Some(Fit::Bottle));
    wait(&mut feed, &|f| f.view.rover_finds.aboard == Some(Fit::Bottle));
    // It rides loose: home in low range, at a crawl.
    assert!(r.throw_lever(&feed));
    for &mark in way.iter().rev().skip(2).step_by(3) {
        if drive_past(&mut r, &feed, mark, 5., 40.).is_none() {
            panic!("stuck going home at {:?}, blocked {} slipping {}, known {:?}", r.pos, r.blocked, r.slipping, r.finds.known);
        }
    }
    let back = drive_to(&mut r, &feed, home, 4., 60.);
    println!("back in {back:?} s, aboard {:?}, known {:?}", r.find_aboard(&feed), r.finds.known);
    assert!(back.is_some(), "never got home: at {:?}", r.pos);
    assert_eq!(r.find_aboard(&feed), Some(Fit::Bottle), "the gentle way home keeps it on the tray");
}

/// A reading aid: the way out to the start cart in each range, with what
/// the hills did to it.
#[test]
#[ignore = "builds the island terrain; prints, checks little"]
fn the_way_out_in_each_range() {
    for low in [false, true] {
        let feed = island(9 * 60);
        let mut r = Rover::default();
        r.start(&feed);
        if low {
            assert!(r.throw_lever(&feed));
        }
        let way = wrecks::way(&feed, Fit::Bottle);
        let (mut t, mut slipped, mut steepest, mut fastest, mut slowest) = (0., 0, 0_f32, 0_f32, f32::MAX);
        let mut said = std::collections::BTreeSet::new();
        for &mark in way.iter().skip(2).step_by(3) {
            let mut left = 60.;
            while left > 0. && (mark - r.pos).xz().length() > 5. {
                let local = Quat::from_rotation_y(-r.yaw) * (mark - r.pos);
                let angle = local.x.atan2(-local.z);
                let mut keys = ButtonInput::default();
                keys.press(KeyCode::KeyW);
                if angle > 0.06 {
                    keys.press(KeyCode::KeyD);
                } else if angle < -0.06 {
                    keys.press(KeyCode::KeyA);
                }
                r.frame(&feed, &keys, 1. / 60.);
                left -= 1. / 60.;
                t += 1. / 60.;
                slipped += u32::from(r.slipping);
                steepest = steepest.max(r.grade_felt());
                fastest = fastest.max(r.speed);
                if t > 3. {
                    slowest = slowest.min(r.speed);
                }
                if let Some(text) = r.range_says(&feed) {
                    said.insert(text);
                }
            }
        }
        println!(
            "{}: {t:.0} s, {:.1} to {fastest:.1} m/s, steepest {:.0}%, slipping {:.1} s, said {said:?}",
            if low { "low" } else { "high" },
            slowest,
            steepest * 100.,
            slipped as f32 / 60.
        );
        assert!(r.pos.distance(wrecks::site(&feed, Fit::Bottle).unwrap().at) < 40., "got there");
    }
}

#[test]
#[ignore = "builds the island terrain"]
fn the_bottle_throws_it_into_the_air_and_the_cell_pays() {
    let plain = island(9 * 60);
    let mut r = Rover::default();
    r.start(&plain);
    r.frame(&plain, &press(Some(KeyCode::KeyJ)), 0.016);
    assert!(!r.flying(), "nothing fitted, nothing happens");
    // Hauled and fitted the honest way is `bot_finds`; here it is on.
    let (mut state, agents) = sim_core::Sim::new(42, sim_core::EVERYONE).snapshot();
    state.rover_kit.owned.push(Fit::Bottle);
    state.rover_kit.fitted.push(Fit::Bottle);
    let mut feed = Feed::from_sim(42, sim_core::Sim::restore(state, agents).unwrap(), 9 * 60);
    let bed = crate::roadbed::RoadBed::lay(&feed, &|x, z| crate::terrain::surface(&feed.ground, x, z));
    let _ = feed.roads.set(std::sync::Arc::new(bed));
    let mut r = Rover::default();
    r.start(&feed);
    r.frame(&feed, &press(None), 0.016);
    let charge = feed.view.rover_kit.charge;
    let ground_y = r.pos.y;
    r.frame(&feed, &press(Some(KeyCode::KeyJ)), 1. / 60.);
    let mut top: f32 = 0.;
    let mut frames = 0;
    for _ in 0..300 {
        r.frame(&feed, &press(None), 1. / 60.);
        top = top.max(r.pos.y - ground_y);
        frames += 1;
        if !r.flying() && frames > 5 {
            break;
        }
    }
    println!("a blast standing still: {top:.2} m up, {:.2} s in the air", frames as f32 / 60.);
    assert!((1.5..2.6).contains(&top), "{top}");
    assert!(!r.flying());
    wait(&mut feed, &|f| f.view.rover_kit.charge == charge - sim_core::HOP);
    // No second blast until the pressure is back.
    r.frame(&feed, &press(Some(KeyCode::KeyJ)), 1. / 60.);
    assert!(!r.flying());
    for _ in 0..200 {
        r.frame(&feed, &press(None), 1. / 60.);
    }
    r.frame(&feed, &press(Some(KeyCode::KeyJ)), 1. / 60.);
    r.frame(&feed, &press(None), 1. / 60.);
    assert!(r.flying());
}
