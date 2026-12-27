//! Whose clock the island keeps while someone is at the wheel. The bot
//! moves in real seconds, so the people it drives among must too: a walker
//! at ten times the clock outruns any delivery. Taking the wheel brings the
//! island down to real time and parking gives the old pace back. Time the
//! bot can only sit through (the bench, the wall, the lead, or the driver
//! holding Q at a standstill) is let run.
use super::*;

/// One island second to one real second.
pub(super) const REAL: u32 = 1;
/// The pace of time the bot sits out: a two-minute bench job takes six seconds.
pub(super) const WAIT: u32 = 20;

#[derive(Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Pace {
    /// The pace the watcher had before taking the wheel.
    before: Option<u32>,
    /// The pace last asked for, and how long until asking again.
    asked: Option<(u32, f32)>,
    /// The island has taken up a pace of ours since the wheel was taken, so
    /// a pause seen now is the driver's own.
    settled: bool,
    /// The driver is holding Q.
    pub hurry: bool,
}

impl Rover {
    /// Time that only passes: nothing the driver could be doing meanwhile.
    pub(super) fn sitting(&self, feed: &Feed) -> bool {
        let f = &feed.view;
        let kit = &f.rover_kit;
        f.rover_grounded.is_some()
            || f.rover_bench.is_some()
            || kit.fitting.is_some()
            || kit.plugged && kit.charge < kit.cell() && self.velocity().length() < 0.5
    }

    fn still(&self) -> bool {
        self.velocity().length() < 0.5 && self.lift.is_none() && self.hand.idle()
    }

    pub(super) fn pace_wanted(&self, feed: &Feed) -> u32 {
        if self.sitting(feed) || self.pace.hurry && self.still() { WAIT } else { REAL }
    }

    /// Whether time is being let run, for the bar.
    pub(super) fn passing(&self, feed: &Feed) -> bool {
        self.pace_wanted(feed) == WAIT && feed.view.speed == WAIT
    }

    pub(super) fn pace_start(&mut self, feed: &Feed) {
        let f = &feed.view;
        let now = if f.speed == 0 { f.resume_speed } else { f.speed };
        self.pace = Pace { before: Some(if now == u32::MAX { 10 } else { now }), ..default() };
    }

    pub(super) fn pace_step(&mut self, feed: &Feed, keys: &ButtonInput<KeyCode>, dt: f32) {
        self.pace.hurry = keys.pressed(KeyCode::KeyQ);
        let wanted = self.pace_wanted(feed);
        let now = feed.view.speed;
        if now == wanted {
            self.pace.settled = true;
            self.pace.asked = None;
            return;
        }
        // Paused from the rail or by a card that needs the island still.
        if now == 0 && self.pace.settled {
            self.pace.asked = None;
            return;
        }
        match &mut self.pace.asked {
            Some((rate, wait)) if *rate == wanted && *wait > 0. => *wait -= dt,
            _ => {
                let _ = feed.input.try_send(Cmd::Rate(wanted));
                self.pace.asked = Some((wanted, 0.5));
            }
        }
    }

    pub(super) fn pace_end(&mut self, feed: &Feed) {
        if let Some(before) = self.pace.before.take() {
            let _ = feed.input.try_send(Cmd::Rate(before));
        }
        self.pace = Pace::default();
    }

    pub(super) fn pace_row(&self, ui: &mut egui::Ui, feed: &Feed) {
        if self.passing(feed) {
            ui.colored_label(crate::theme::LAMP, format!("Time is passing · {WAIT}× the clock"));
        } else if feed.view.speed == 0 {
            ui.colored_label(crate::theme::LAMP, "The island is paused · the pause button on the left starts it");
        }
    }
}

#[cfg(test)]
fn until(feed: &mut Feed, what: impl Fn(&Feed) -> bool) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !what(feed) {
        assert!(std::time::Instant::now() < end, "the island never took the pace");
        std::thread::sleep(std::time::Duration::from_millis(5));
        feed.refresh();
    }
}

#[test]
fn the_island_keeps_the_bots_time() {
    let mut feed = Feed::at(42, 740);
    let _ = feed.input.try_send(Cmd::Rate(10));
    until(&mut feed, |f| f.view.speed == 10);
    let mut rover = Rover::default();
    rover.start(&feed);
    rover.pace_start(&feed);
    let idle = ButtonInput::default();
    rover.pace_step(&feed, &idle, 0.016);
    until(&mut feed, |f| f.view.speed == REAL);
    // A walker covers in a real second what they cover in an island second:
    // well under the bot's own pace.
    let top = rover.handling(&feed).top;
    assert!(top > 4. * 1.4, "the bot outruns anyone on foot at {top} m/s");
    rover.pace_step(&feed, &idle, 0.016);
    assert!(rover.pace.settled && rover.pace.asked.is_none());

    // Holding Q at a standstill lets time run; rolling does not.
    let mut held = ButtonInput::default();
    held.press(KeyCode::KeyT);
    rover.pace_step(&feed, &held, 0.016);
    assert_eq!(rover.pace_wanted(&feed), REAL);
    held.release(KeyCode::KeyT);
    held.press(KeyCode::KeyQ);
    rover.speed = 3.;
    rover.pace_step(&feed, &held, 0.016);
    assert_eq!(rover.pace_wanted(&feed), REAL);
    rover.speed = 0.;
    rover.pace_step(&feed, &held, 0.016);
    until(&mut feed, |f| f.view.speed == WAIT);
    assert!(rover.passing(&feed));
    rover.pace_step(&feed, &idle, 0.016);
    until(&mut feed, |f| f.view.speed == REAL);

    // The driver's own pause is left alone, and resuming is real time.
    rover.pace_step(&feed, &idle, 0.016);
    let _ = feed.input.try_send(Cmd::Rate(0));
    until(&mut feed, |f| f.view.speed == 0);
    rover.pace_step(&feed, &idle, 1.);
    rover.pace_step(&feed, &idle, 1.);
    assert!(rover.pace.asked.is_none());
    let _ = feed.input.try_send(feed.view.pause_or_resume());
    until(&mut feed, |f| f.view.speed == REAL);

    // Parking hands the watcher's pace back.
    rover.pace_end(&feed);
    until(&mut feed, |f| f.view.speed == 10);
}
