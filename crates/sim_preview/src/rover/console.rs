//! What the driver reads at the wheel, and what comes back for a delivery.
//!
//! The job in hand says who it is for and what it means to them, in one
//! line under the next thing to do. The bottom of the screen is a single
//! strip: what the bot has earned, what is left in its cell, and only the
//! keys that would do something this moment (H shows the rest). Whoever
//! pays for a delivery turns to the bot, waves and says so, and what they
//! gave rises over their head. A bag nobody was in to receive says that.
use super::*;
use crate::theme::*;
use egui::{Align2, FontId, Stroke, vec2};
use sim_core::{Act, TREAD, Thanks};

/// Somebody who has just put a hand in their pocket for the bot.
#[derive(Clone, Copy, Debug)]
pub(super) struct Thanked {
    pub who: usize,
    pub amount: u64,
    pub t: f32,
}

/// How long the thanks stay over their head.
const SHOWN: f32 = 4.;
/// How long a delivery waits for its thanks before saying nobody was in.
const UNSEEN: f32 = 1.5;

#[derive(Default)]
pub(super) struct Console {
    /// Every key on the strip, not only the ones that do something now.
    pub help: bool,
    pub thanked: Option<Thanked>,
    seen_deliveries: Option<u64>,
    /// A delivery nobody has thanked the bot for yet, and for how long.
    unseen: Option<(usize, f32)>,
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

impl Rover {
    /// Whoever is at work in a shop now: the one who would see a bag arrive.
    pub(super) fn keeper(&self, feed: &Feed, station: usize) -> Option<usize> {
        let d = &feed.data;
        feed.view.poses.iter().enumerate().position(|(j, pose)| {
            d.people[j].is_active() && d.people[j].machine.is_none() && pose.room == station && pose.act == Act::Work
        })
    }

    /// What a bag of salt would mean at this stop, and who is there for it.
    pub(super) fn salt_why(&self, feed: &Feed, i: usize) -> String {
        let f = &feed.view;
        let s = f.salt_stops[i];
        let shed = feed.data.rooms[s.station].key == "bay-kelp-shed";
        let short = s.low.saturating_sub(s.bags);
        let need = match (shed, s.bags) {
            _ if !s.space => "The shelf is full: nothing is wanted here just now".to_string(),
            (true, 0) => "Out of salt: no kelp gets cured until a bag arrives".into(),
            (false, 0) => "None left on the counter for anyone to buy".into(),
            (true, n) if short > 0 => format!("Down to {n}: {short} more and the next batch of kelp gets cured"),
            (false, n) if short > 0 => format!("Down to {n} on the counter: {short} more sees the day out"),
            (true, n) => format!("{n} in stock: a spare for the curing racks"),
            (false, n) => format!("{n} in stock: a spare for the counter"),
        };
        let name = |who: usize| first(&feed.data.people[who].name).to_string();
        let who = match (self.calls.asked(i), self.keeper(feed, s.station)) {
            _ if self.taker_out(i).is_some() => {
                format!("{} has come out for it: hold it out to them, or set it on the pad", name(self.taker_out(i).unwrap()))
            }
            (Some((who, minute)), _) => {
                format!("{} asked you · {} min left", name(who), (minute + 180).saturating_sub(f.minute))
            }
            (_, Some(who)) => format!("{} is in to take it", name(who)),
            _ => "nobody is in, so it goes on the shelf unseen".into(),
        };
        format!("{need}   ·   {who}")
    }

    /// Who the job in hand is for and why it matters to them.
    pub(super) fn why(&self, feed: &Feed) -> Option<String> {
        if self.spill.is_some() {
            return None;
        }
        if let Some(why) = self.mend_why(feed) {
            return Some(why);
        }
        if let Some(why) = self.find_why(feed) {
            return Some(why);
        }
        if self.plating(feed) {
            return self.plate_why(feed);
        }
        Some(self.salt_why(feed, self.stop))
    }

    fn plate_why(&self, feed: &Feed) -> Option<String> {
        let f = &feed.view;
        let job = self.plate.job?;
        let name = first(&feed.data.people[job.who].name);
        let place = &feed.data.rooms[f.poses[job.who].room].name;
        let meal = match f.minute % 1440 / 60 {
            0..=10 => "breakfast",
            11..=15 => "lunch",
            _ => "supper",
        };
        let state = match f.meal_calls.iter().find(|c| c.who == job.who) {
            Some(call) => {
                let hours = f.minute.saturating_sub(call.since) / 60;
                if hours >= 2 {
                    format!("{name} has been at it for {hours} hours and missed {meal}")
                } else {
                    format!("{name} is working through {meal}")
                }
            }
            None => format!("{name} might like it"),
        };
        Some(match f.rover_meal {
            Some(meal) => {
                let age = f.minute.saturating_sub(meal.took);
                let heat = match age {
                    0..40 => "the plate is hot".to_string(),
                    40..100 => format!("cold in {} min", 100 - age),
                    _ => "the plate has gone cold".to_string(),
                };
                let left = match ((1. - self.plate.lost) * 100.).round() as u32 {
                    100 => "not a drop spilt".to_string(),
                    0 => "the plate is empty".to_string(),
                    n => format!("{n}% still on the plate"),
                };
                format!("{state}   ·   {heat}   ·   {left}")
            }
            None => format!("{state}   ·   at the {place}"),
        })
    }

    /// Watch for what a delivery earned, or that nobody saw it arrive.
    pub(super) fn console_step(&mut self, feed: &Feed, tip: Option<sim_core::Tip>, dt: f32) {
        let f = &feed.view;
        if let Some(seen) = self.console.seen_deliveries
            && f.rover_deliveries > seen
        {
            self.console.unseen = Some((f.salt_stops[self.stop].station, 0.));
        }
        self.console.seen_deliveries = Some(f.rover_deliveries);
        if let Some(tip) = tip {
            self.console.unseen = None;
            self.console.thanked = Some(Thanked { who: tip.who, amount: tip.amount, t: 0. });
            if tip.thanks == Thanks::Shelf {
                let shed = feed.data.rooms[feed.data.people[tip.who].job].key == "bay-kelp-shed";
                let lines: [&str; 3] = if shed {
                    [
                        "Salt! That’s tomorrow’s kelp cured. Here, for your trouble.",
                        "You read my mind. The racks were nearly bare.",
                        "On the pad, lovely. That saves me the walk to the ferry.",
                    ]
                } else {
                    [
                        "Straight onto the counter with that. Here, for the wheels.",
                        "That’ll be gone by supper. Thank you, little one.",
                        "Nobody asked you, and you came anyway. Have this.",
                    ]
                };
                self.calls.thank(tip.who, lines[tip.serial as usize % 3]);
            }
        }
        if let Some(k) = &mut self.console.thanked {
            k.t += dt;
            if k.t > SHOWN {
                self.console.thanked = None;
            }
        }
        if let Some((station, t)) = &mut self.console.unseen {
            *t += dt;
            if *t > UNSEEN {
                let shop = &feed.data.rooms[*station].name;
                let note = match self.taken_in_by() {
                    Some(who) => format!("{} took it in to the {shop} for them", first(&feed.data.people[who].name)),
                    None => format!("On the shelf at the {shop} · nobody was in to see it arrive"),
                };
                self.gear_flash(note);
                self.console.unseen = None;
            }
        }
    }

    /// The one who is thanking the bot this moment, and for how long.
    pub(super) fn thanking(&self) -> Option<(usize, f32)> {
        self.console.thanked.map(|k| (k.who, k.t))
    }

    /// What they gave, rising over their head.
    pub(super) fn thanks_float(
        &self,
        ctx: &egui::Context,
        feed: &Feed,
        project: &impl Fn(Vec3) -> Option<egui::Pos2>,
    ) {
        let Some(k) = self.console.thanked else { return };
        let head = crate::location(feed, k.who) + Vec3::Y * 2.2;
        let Some(at) = project(head) else { return };
        let fade = ((SHOWN - k.t) / 1.2).clamp(0., 1.);
        let rise = 46. * (1. - (-k.t * 1.6).exp());
        let at = at - vec2(0., 30. + rise);
        let p = ctx.layer_painter(egui::LayerId::background());
        let ink = LAMP.gamma_multiply(fade);
        let text = p.layout_no_wrap(format!("+{}", k.amount), FontId::proportional(26.), ink);
        let size = text.size() + vec2(40., 10.);
        let card = Align2::CENTER_CENTER.anchor_size(at, size);
        p.rect_filled(card, size.y / 2., NIGHT.gamma_multiply(fade * 0.85));
        let coin = egui::pos2(card.left() + 17., card.center().y);
        p.circle(coin, 9., ink, Stroke::new(2_f32, ON_LAMP.gamma_multiply(fade)));
        p.circle_stroke(coin, 4.5, Stroke::new(1.5_f32, ON_LAMP.gamma_multiply(fade)));
        p.galley(egui::pos2(card.left() + 32., card.center().y - text.size().y / 2.), text, ink);
    }

    /// Tips and the cell as small gauges at the head of the strip.
    pub(super) fn gauges(&self, ui: &mut egui::Ui, feed: &Feed) {
        let kit = &feed.view.rover_kit;
        let all = self.gear_status(feed);
        let (coin, _) = ui.allocate_exact_size(vec2(16., 22.), egui::Sense::hover());
        ui.painter().circle(coin.center(), 7., LAMP, Stroke::new(1.5_f32, ON_LAMP));
        ui.label(egui::RichText::new(kit.tips.to_string()).size(15.).color(BRIGHT)).on_hover_text(&all);
        ui.add_space(8.);
        // Two instruments: how fast it is going and what is left in the cell.
        // The needles have weight: they lag the throttle and tremble while
        // the wheels spin.
        let part = kit.charge as f32 / kit.cell().max(1) as f32;
        let (dial, _) = ui.allocate_exact_size(vec2(54., 54.), egui::Sense::hover());
        crate::console::gauge(
            ui, egui::Id::new("rover speed"), dial, self.velocity().length() * 3.6 / 60., None,
            if self.slipping { 1. } else { self.bumps.push.length().max(self.gearbox.spin * 0.6).min(1.) }, 7, "km/h",
        );
        self.range_lever(ui);
        let low = self.range() == super::range::Range::Low;
        ui.label(egui::RichText::new(self.range().name()).size(14.).color(if low { LAMP } else { FADED }));
        let (dial, response) = ui.allocate_exact_size(vec2(54., 54.), egui::Sense::hover());
        crate::console::gauge(ui, egui::Id::new("rover cell"), dial, part, Some((0., 0.2)), 0., 5, "cell");
        response.on_hover_text(&all);
        let range = kit.range();
        let far = if range >= 1000 { format!("{:.1} km", range as f32 / 1000.) } else { format!("{range} m") };
        ui.label(egui::RichText::new(far).size(14.).color(FADED));
        let worn = (kit.tread * 100 / TREAD).min(100);
        if worn >= 60 {
            ui.add_space(6.);
            ui.label(
                egui::RichText::new(if worn >= 100 { "Tyres bald".to_string() } else { format!("Tyres {worn}% worn") })
                    .size(14.)
                    .color(LAMP),
            );
        }
        ui.add_space(14.);
    }
}

#[test]
fn a_stop_says_what_a_bag_would_mean_and_who_is_in() {
    let feed = Feed::at(42, 9 * 60);
    let mut rover = Rover::default();
    rover.start(&feed);
    for i in 0..feed.view.salt_stops.len() {
        let why = rover.salt_why(&feed, i);
        assert!(
            why.contains("is in to take it") || why.contains("nobody is in"),
            "who is there to see it: {why}"
        );
        assert!(!why.starts_with(' ') && why.contains("   ·   "), "{why}");
    }
    assert_eq!(rover.why(&feed), Some(rover.salt_why(&feed, rover.stop)));
    rover.spill = Some(rover.pos);
    assert!(rover.why(&feed).is_none(), "a dropped bag needs no reason");
}

#[test]
fn the_brake_slops_a_plate_and_coasting_does_not() {
    use super::plate::slop;
    // Off the throttle the bot slows at 6 m/s²; the brake is 20.
    assert_eq!(slop(6., 6.6, 0.5), 0.);
    let braked = slop(20., 6.6, 0.2);
    assert!((0.15..0.35).contains(&braked), "{braked}");
    assert!(slop(400., 6.6, 0.016) <= 0.35, "one knock never empties it");
    assert!(slop(8., 8.1, 1.) == 0., "rails hold a fast corner");
}

#[test]
fn whoever_tips_is_shown_thanking_the_bot() {
    let feed = Feed::at(42, 9 * 60);
    let mut rover = Rover::default();
    rover.start(&feed);
    let who = (0..feed.data.people.len()).find(|&i| feed.data.people[i].machine.is_none()).unwrap();
    let tip = sim_core::Tip { serial: 1, who, amount: 1, minute: feed.view.minute, thanks: Thanks::Shelf };
    rover.console_step(&feed, Some(tip), 0.5);
    assert_eq!(rover.thanking().map(|t| t.0), Some(who));
    assert!(rover.wave_back(who).is_some(), "they wave");
    assert_eq!(rover.caption(&feed).map(|c| c.0), Some(who), "and say so");
    for _ in 0..10 {
        rover.console_step(&feed, None, 0.5);
    }
    assert!(rover.thanking().is_none());
}
