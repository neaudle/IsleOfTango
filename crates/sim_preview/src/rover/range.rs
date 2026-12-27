//! The box between the motor and the wheels: two ranges and a lever.
//!
//! High is for roads. The wheels turn fast for what the motor gives, so it
//! is quicker on the level than the bot has ever been, but a climb takes
//! the speed off it, it stops pulling on a slope it could have walked up in
//! low, and off the throttle on a steep way down it runs on instead of
//! slowing. Low is the same motor through more teeth: a third of the speed,
//! more pull, a slope and a half, and a way down held to a crawl without
//! the brake. It is also the careful one: nothing it does on the level is
//! sharp enough to slop an open plate or start a pile of bags sliding.
//! Which one a hill or a load wants is read off the hill, before it.
//!
//! X throws the lever. The box is out of mesh for a moment while it goes
//! across and the bot rolls free; the body takes the clunk on its springs.
//! Low will not go in above a crawl: the lever comes back against the hand
//! and the strip says how slow to be.
use super::*;
use crate::theme::*;
use egui::{Align2, FontId, Stroke, pos2, vec2};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) enum Range {
    #[default]
    High,
    Low,
}

/// What each range makes of the motor: top speed, pull, slope added to
/// what the wheels hold, and the share of its speed a climb at the limit
/// takes off it.
const TOP: [f32; 2] = [1.3, 0.45];
const PULL: [f32; 2] = [1., 1.4];
const HOLD: [f32; 2] = [0., 0.2];
const BOG: [f32; 2] = [0.78, 0.2];
/// How hard it slows with the throttle shut on the level, and how much of
/// that a way down takes back for each unit of slope.
/// Neither range slows harder than an open plate or a pile of bags will
/// ride (`plate::slop`): low is the careful one, not the rough one.
const COAST: [f32; 2] = [6., 6.];
const RUN_ON: [f32; 2] = [24., 4.];
/// Out of mesh, it only rolls.
const ROLLING: f32 = 1.4;
/// Seconds the lever takes to go across, and how long a refusal shows.
const THROW: f32 = 0.34;
const GRIND: f32 = 2.6;
/// Low goes in at its own top speed and a little over, not above.
const MESH: f32 = 0.7;
/// How long it labours in high on a climb before the strip says so.
const LABOUR: f32 = 0.9;

impl Range {
    fn i(self) -> usize {
        self as usize
    }

    fn other(self) -> Self {
        match self {
            Self::High => Self::Low,
            Self::Low => Self::High,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::High => "High",
            Self::Low => "Low",
        }
    }

    /// The handling of the bot as fitted, through this range.
    pub(super) fn through(self, mut h: sim_core::Handling) -> sim_core::Handling {
        h.top *= TOP[self.i()];
        h.pick_up *= PULL[self.i()];
        h.grade += HOLD[self.i()];
        h
    }

    /// The slope this range adds to what the wheels hold.
    pub(super) fn hold(self) -> f32 {
        HOLD[self.i()]
    }

    /// The share of its top speed left on a climb that is `share` of the
    /// steepest it can hold.
    pub(super) fn climbing(self, share: f32) -> f32 {
        1. - BOG[self.i()] * share.clamp(0., 1.)
    }

    /// Throttle shut on a slope of `grade` along the way it rolls (down is
    /// negative): how hard it slows, metres a second each second. Below
    /// nothing, it is gathering speed instead.
    pub(super) fn coast(self, grade: f32) -> f32 {
        (COAST[self.i()] + RUN_ON[self.i()] * grade.min(0.)).max(-3.)
    }
}

#[derive(Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Shift {
    pub range: Range,
    /// Seconds left out of mesh.
    neutral: f32,
    /// Where the lever is in its gate: 0 at high, 1 at low.
    lever: f32,
    lever_v: f32,
    /// Seconds a refused shift is still being said.
    grind: f32,
    /// The slope along the way it is going, smoothed (down is negative).
    pub grade: f32,
    /// Seconds it has laboured on a climb in high.
    labour: f32,
    /// The wheels are turning faster than the ground is passing.
    pub spin: f32,
    /// The driver has thrown the lever at least once.
    used: bool,
}

impl Rover {
    /// The range the box is in.
    pub(super) fn range(&self) -> Range {
        self.gearbox.range
    }

    /// The slope along the way it is going, as the box feels it.
    #[cfg(test)]
    pub(super) fn grade_felt(&self) -> f32 {
        self.gearbox.grade
    }

    /// Out of mesh this moment: nothing drives the wheels.
    pub(super) fn out_of_mesh(&self) -> bool {
        self.gearbox.neutral > 0.
    }

    /// The fastest the bot may be rolling for low to go in.
    fn mesh_speed(&self, feed: &Feed) -> f32 {
        Range::Low.through(feed.view.rover_kit.handling()).top + MESH
    }

    /// The lever, once a frame.
    pub(super) fn range_step(&mut self, feed: &Feed, keys: &ButtonInput<KeyCode>, dt: f32) {
        if keys.just_pressed(KeyCode::KeyX) {
            self.throw_lever(feed);
        }
        let s = &mut self.gearbox;
        s.neutral = (s.neutral - dt).max(0.);
        s.grind = (s.grind - dt).max(0.);
        s.spin = (s.spin - dt * 3.).max(0.);
        // The lever is sprung into each end of its gate: it goes across
        // fast, strikes the stop and is still.
        let rest = s.range.i() as f32;
        let steps = (dt * 240.).ceil().max(1.) as u32;
        let h = dt / steps as f32;
        for _ in 0..steps {
            s.lever_v += ((rest - s.lever) * 900. - s.lever_v * 30.) * h;
            s.lever += s.lever_v * h;
            if !(-0.04..=1.04).contains(&s.lever) {
                s.lever = s.lever.clamp(-0.04, 1.04);
                s.lever_v *= -0.3;
            }
        }
    }

    /// Throw the lever across. False when the box would not take it.
    pub(super) fn throw_lever(&mut self, feed: &Feed) -> bool {
        if self.out_of_mesh() {
            return false;
        }
        let to = self.gearbox.range.other();
        self.gearbox.used = true;
        if to == Range::Low && self.speed.abs() > self.mesh_speed(feed) {
            // The dogs ride over each other: the lever comes back and the
            // body feels it.
            self.gearbox.lever_v += 9.;
            self.gearbox.grind = GRIND;
            self.springs_kick(Vec3::new(-0.25, 0.3, 0.));
            return false;
        }
        self.gearbox.range = to;
        self.gearbox.neutral = THROW;
        self.gearbox.grind = 0.;
        self.gearbox.labour = 0.;
        // The clunk: low takes hold of a rolling bot and the nose goes
        // down; high lets it go and the body sits back.
        let rolling = (self.speed.abs() / 3.).min(1.) * self.speed.signum();
        let nose = match to {
            Range::Low => -0.35 - 0.75 * rolling.abs(),
            Range::High => 0.3 + 0.3 * rolling.abs(),
        };
        self.springs_kick(Vec3::new(nose * if self.speed < -0.2 { -1. } else { 1. }, 0., -0.3));
        true
    }

    /// What the range and the hill make of the throttle this frame: the
    /// speed asked for and how hard the bot is taken toward it. `top` is the
    /// most it would do on the level, as loaded and on this ground.
    pub(super) fn drive_through(&mut self, feed: &Feed, throttle: f32, top: f32, h: &sim_core::Handling, dt: f32) -> (f32, f32) {
        let pull = h.pick_up;
        let range = self.gearbox.range;
        // The slope along the way it is going, or would go.
        let way = if self.speed.abs() > 0.3 { self.speed.signum() } else if throttle != 0. { throttle.signum() } else { 0. };
        let grade = if way == 0. {
            0.
        } else {
            // Over a couple of metres: a hill, not a tussock.
            let ahead = self.heading() * way;
            ((ground(feed, self.pos + ahead).y - ground(feed, self.pos - ahead).y) / 2.).clamp(-1., 1.)
        };
        let s = &mut self.gearbox;
        s.grade += (grade - s.grade) * (1. - (-5. * dt).exp());
        if s.neutral > 0. {
            return (0., ROLLING);
        }
        if throttle == 0. {
            let slow = range.coast(s.grade);
            s.labour = 0.;
            return if slow >= 0. || self.speed.abs() < 0.3 {
                (0., slow.max(0.5))
            } else {
                // It runs on down the hill, as fast as it will go.
                (self.speed.signum() * top * 1.2, -slow)
            };
        }
        // The climb as a share of the steepest the motor holds in this
        // range on dry ground: this is the motor's work, not the tyres'.
        let share = if throttle * way > 0. { (s.grade / h.grade.max(0.05)).max(0.) } else { 0. };
        // Labouring: the climb has high down to less than low would make
        // of the same hill.
        let in_low = share * h.grade / (h.grade + Range::Low.hold());
        let labouring = range == Range::High
            && TOP[0] * Range::High.climbing(share) < TOP[1] * Range::Low.climbing(in_low)
            && self.speed.abs() < top * 0.5;
        s.labour = if labouring { s.labour + dt } else { (s.labour - dt * 2.).max(0.) };
        // More pull than the ground will take turns the wheels on the spot.
        if pull > self.grip.acceleration * 1.02 && throttle * self.speed >= 0. && self.speed.abs() < top * range.climbing(share) * 0.8 {
            s.spin = 1.;
        }
        ((throttle * top * range.climbing(share)).max(-3.), pull)
    }

    /// Whether low would hold the slope the wheels are slipping on.
    fn low_would_hold(&self) -> bool {
        self.gearbox.range == Range::High && self.gearbox.grade < self.grip.grade + Range::Low.hold() * 0.9
    }

    /// The one thing the box has to say, if anything.
    pub(super) fn range_says(&self, feed: &Feed) -> Option<String> {
        let s = &self.gearbox;
        if s.grind > 0. {
            return Some(format!(
                "Too fast for low range · under {:.0} km/h, then X",
                (self.mesh_speed(feed) * 3.6).floor()
            ));
        }
        if self.slipping && self.low_would_hold() {
            return Some("Wheels slipping in high range · X for low".into());
        }
        if s.labour > LABOUR {
            return Some(if self.speed.abs() <= self.mesh_speed(feed) {
                "Labouring on the climb · X for low range".into()
            } else {
                format!("Labouring on the climb · ease off to {:.0} km/h, then X for low range", (self.mesh_speed(feed) * 3.6).floor())
            });
        }
        None
    }

    /// What X would do now, for its cap, and whether it is the thing to do.
    pub(super) fn range_cap(&self, feed: &Feed) -> (String, bool) {
        let to = self.gearbox.range.other();
        let wanted = self.gearbox.grind > 0. || self.gearbox.labour > LABOUR || self.slipping && self.low_would_hold();
        let ready = to == Range::High || self.speed.abs() <= self.mesh_speed(feed);
        (format!("{} range", to.name()), wanted && ready || !self.gearbox.used && self.gearbox.labour > 0.)
    }

    /// The lever in its gate beside the speed dial: a slot in a plate, H at
    /// the top and L at the bottom, and a knob on a stalk that is wherever
    /// the lever is.
    pub(super) fn range_lever(&self, ui: &mut egui::Ui) {
        let s = &self.gearbox;
        let (rect, response) = ui.allocate_exact_size(vec2(34., 54.), egui::Sense::hover());
        let p = ui.painter();
        let plate = rect.shrink2(vec2(1., 1.));
        p.rect_filled(plate.translate(vec2(0., 1.5)), 5., egui::Color32::from_black_alpha(120));
        p.rect_filled(plate, 5., egui::Color32::from_rgb(96, 80, 48));
        p.rect_filled(plate.shrink(1.2), 4., egui::Color32::from_rgb(23, 36, 32));
        let x = plate.left() + 12.;
        let (top, bottom) = (plate.top() + 11., plate.bottom() - 11.);
        // The slot, and a notch at each end where the lever sits.
        p.line_segment([pos2(x, top), pos2(x, bottom)], Stroke::new(5_f32, egui::Color32::from_rgb(7, 11, 10)));
        for y in [top, bottom] {
            p.circle_filled(pos2(x, y), 4.2, egui::Color32::from_rgb(7, 11, 10));
        }
        let low = s.range == Range::Low;
        let grind = s.grind > GRIND - 0.5;
        for (y, letter, on) in [(top, "H", !low), (bottom, "L", low)] {
            let ink = if on && grind { TROUBLE } else if on { LAMP } else { FADED.gamma_multiply(0.7) };
            p.text(pos2(plate.right() - 8., y), Align2::CENTER_CENTER, letter, FontId::proportional(13.), ink);
        }
        // The knob: a stalk from the pivot behind the plate, then the ball.
        let at = pos2(x, top + (bottom - top) * s.lever.clamp(-0.06, 1.06));
        let pivot = pos2(x, (top + bottom) / 2.);
        p.line_segment([pivot, at], Stroke::new(2.6_f32, egui::Color32::from_rgb(150, 130, 84)));
        p.circle_filled(at + vec2(0.8, 1.6), 6.4, egui::Color32::from_black_alpha(110));
        p.circle_filled(at, 6.2, if self.out_of_mesh() { egui::Color32::from_rgb(232, 200, 140) } else { egui::Color32::from_rgb(201, 154, 74) });
        p.circle_filled(at - vec2(1.6, 1.9), 2.3, egui::Color32::from_white_alpha(70));
        if s.lever_v.abs() > 0.05 || s.neutral > 0. || s.grind > 0. {
            ui.ctx().request_repaint();
        }
        response.on_hover_text(match s.range {
            Range::High => "High range: fast on the road, weak on a climb · X for low",
            Range::Low => "Low range: slow, pulls hard, holds a hill · X for high",
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_trades_speed_for_pull_and_slope() {
        let stock = sim_core::Kit::default().handling();
        let (high, low) = (Range::High.through(stock), Range::Low.through(stock));
        assert!(high.top > stock.top * 1.2, "high is quicker than the bot was");
        assert!(low.top < high.top * 0.4 && low.top > 3.);
        assert!(low.pick_up > high.pick_up * 1.3);
        // Low is the careful range: pulling away and shutting the throttle
        // both stay under what slops an open plate.
        assert!(low.pick_up < 6.6 && Range::Low.coast(0.) < 6.6);
        assert!(low.grade > high.grade + 0.15);
        // A climb at the limit takes most of high's speed and little of low's,
        // so that near the limit low is the quicker way up.
        assert!(high.top * Range::High.climbing(1.) < low.top * Range::Low.climbing(1.));
        assert!(high.top * Range::High.climbing(0.3) > low.top);
        // Off the throttle on a steep way down high runs on and low holds.
        assert!(Range::High.coast(-0.3) < 0. && Range::Low.coast(-0.3) > 4.);
        assert!(Range::High.coast(0.) > 5. && Range::High.coast(0.2) == Range::High.coast(0.));
    }

    #[test]
    #[ignore = "builds the island terrain"]
    fn low_climbs_what_high_slips_on_and_holds_the_way_down() {
        use KeyCode::*;
        let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), 0);
        let mut r = Rover::default();
        r.start(&feed);
        // The dry, roughly 44% hillside above the bay (`traction::climb_by_claw`).
        let start = ground(&feed, Vec3::new(20043.037, 0., -46.4));
        r.pos = start;
        r.yaw = 0.;
        let step = |r: &mut Rover, keys: &[KeyCode]| {
            let mut input = ButtonInput::default();
            for &k in keys {
                input.press(k);
            }
            r.frame(&feed, &input, 1. / 60.);
        };
        for _ in 0..40 {
            step(&mut r, &[KeyW]);
        }
        assert!(r.slipping && r.pos.distance(start) < 0.05, "high slips at the foot of it");
        let says = r.range_says(&feed).unwrap_or_default();
        assert!(says.contains("X for low"), "{says}");
        assert!(r.range_cap(&feed).1, "and the X cap is lit");
        step(&mut r, &[KeyX]);
        assert_eq!(r.range(), Range::Low);
        let mut fastest = 0_f32;
        for _ in 0..150 {
            step(&mut r, &[KeyW]);
            fastest = fastest.max(r.speed);
        }
        let low = r.handling(&feed).top;
        eprintln!("low climbed {:.2} m at up to {fastest:.2} m/s of {low:.2}", r.pos.y - start.y);
        assert!(!r.slipping && r.pos.y > start.y + 1., "low walks up it");
        assert!(fastest < low && fastest > 1.5);

        // Dropping into low on the move is felt: the nose goes down on the
        // springs and comes back within the second.
        let top = r.pos;
        let level = ground(&feed, r.bumps.home.unwrap().0);
        r.pos = level;
        r.set_velocity(Vec3::ZERO);
        assert!(r.throw_lever(&feed));
        for _ in 0..90 {
            step(&mut r, &[]);
        }
        for _ in 0..40 {
            step(&mut r, &[KeyW]);
        }
        let rolling = r.speed;
        let before = r.sprung().x;
        step(&mut r, &[KeyW, KeyX]);
        assert_eq!(r.range(), Range::Low);
        let mut dip = 0_f32;
        let mut lost = 0_f32;
        for _ in 0..30 {
            step(&mut r, &[KeyW]);
            dip = dip.min(r.sprung().x - before);
            lost = lost.max(rolling - r.speed);
        }
        eprintln!("into low at {rolling:.2} m/s: nose {:.1}° down, {lost:.2} m/s lost in the throw", dip.to_degrees());
        assert!(dip < -0.03 && dip > -0.13, "{dip}");
        for _ in 0..90 {
            step(&mut r, &[KeyW]);
        }
        assert!(r.sprung().x.abs() < 0.03);

        // Coming back down with the throttle shut: low holds it to a stop,
        // high runs on and has to be braked.
        let mut down = |range: Range| {
            r.pos = top;
            r.yaw = std::f32::consts::PI;
            r.set_velocity(Vec3::ZERO);
            for _ in 0..30 {
                step(&mut r, &[]);
            }
            if r.range() != range {
                assert!(r.throw_lever(&feed));
            }
            for _ in 0..30 {
                step(&mut r, &[]);
            }
            r.speed = 2.5;
            for _ in 0..36 {
                step(&mut r, &[]);
            }
            eprintln!("{range:?} down the hill: {:.2} m/s after 0.6 s, grade {:.2}", r.speed, r.gearbox.grade);
            r.speed
        };
        assert!(down(Range::Low) < 0.3);
        let ran = down(Range::High);
        assert!(ran > 3., "high runs on: {ran}");
        for _ in 0..40 {
            step(&mut r, &[Space]);
        }
        assert!(r.speed.abs() < 0.2, "and the brake still stops it");
    }

    #[test]
    fn the_lever_goes_across_and_low_will_not_go_in_at_speed() {
        let feed = Feed::at(42, 9 * 60);
        let mut r = Rover::default();
        r.start(&feed);
        let idle = ButtonInput::default();
        let mut x = ButtonInput::default();
        x.press(KeyCode::KeyX);
        assert_eq!(r.range(), Range::High);
        // Rolling at road speed the box refuses, says why, and stays put.
        r.speed = 8.;
        r.range_step(&feed, &x, 0.016);
        assert_eq!(r.range(), Range::High);
        assert!(r.range_says(&feed).is_some_and(|t| t.starts_with("Too fast for low")), "{:?}", r.range_says(&feed));
        assert!(r.gearbox.lever_v > 0. && !r.out_of_mesh());
        for _ in 0..240 {
            r.range_step(&feed, &idle, 1. / 60.);
        }
        assert!(r.gearbox.lever.abs() < 0.02, "the lever comes back: {}", r.gearbox.lever);
        assert!(r.range_says(&feed).is_none());
        // At a crawl it goes in: out of mesh for a moment, the nose dips,
        // and the lever is at the other end of its gate.
        r.speed = 3.;
        r.range_step(&feed, &x, 0.016);
        assert_eq!(r.range(), Range::Low);
        assert!(r.out_of_mesh() && r.springs.kicked().x < 0.);
        // A second press while it is going across does nothing.
        assert!(!r.throw_lever(&feed));
        for _ in 0..60 {
            r.range_step(&feed, &idle, 1. / 60.);
        }
        assert!(!r.out_of_mesh() && (r.gearbox.lever - 1.).abs() < 0.02);
        assert!(r.handling(&feed).top < 4.);
        assert_eq!(r.range_cap(&feed).0, "High range");
        // High goes in at any speed.
        r.speed = 3.5;
        assert!(r.throw_lever(&feed));
        assert_eq!(r.range(), Range::High);
    }
}
