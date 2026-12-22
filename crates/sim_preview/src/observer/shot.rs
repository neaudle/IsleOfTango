//! Wall-clock timing keeps shots readable even when the island runs at Max.
const SHOT_SECONDS: f64 = 8.;
/// How long an ended story keeps its last view and caption. At Max a wall
/// second is hundreds of island minutes, so holding longer shows unrelated
/// activity under an old headline; after this the director lets the story go.
pub(super) const AFTERMATH_SECONDS: f64 = 3.;
/// The aftermath at Max, where the next live story is already under way and
/// an hour of island time passes in well under a second.
pub(super) const MAX_AFTERMATH_SECONDS: f64 = 1.;

#[derive(Clone, Copy)]
pub(super) struct Cue {
    pub event: u64,
    pub priority: u8,
    pub live: bool,
}

#[derive(Default)]
pub(super) struct Shot {
    until: f64,
    was_live: bool,
}

impl Shot {
    pub fn start(&mut self, now: f64) {
        self.until = now + SHOT_SECONDS;
        self.was_live = true;
    }

    pub fn permits_cut(&mut self, now: f64, live: bool, aftermath: f64) -> bool {
        if self.was_live && !live {
            // The aftermath replaces the rest of the live shot: the action is
            // over, so only the time to read what happened remains.
            self.until = now + aftermath;
        }
        self.was_live = live;
        now >= self.until
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holds_each_shot_and_gives_the_aftermath_time_to_read() {
        let mut shot = Shot::default();
        assert!(shot.permits_cut(0., false, AFTERMATH_SECONDS));
        shot.start(0.);
        assert!(!shot.permits_cut(7.9, true, AFTERMATH_SECONDS));
        assert!(shot.permits_cut(8., true, AFTERMATH_SECONDS));
        assert!(!shot.permits_cut(9., false, AFTERMATH_SECONDS));
        assert!(!shot.permits_cut(11.9, false, AFTERMATH_SECONDS));
        assert!(shot.permits_cut(12., false, AFTERMATH_SECONDS));
    }

    #[test]
    fn a_story_that_ends_early_holds_only_its_aftermath() {
        let mut shot = Shot::default();
        shot.start(0.);
        assert!(!shot.permits_cut(1., false, AFTERMATH_SECONDS));
        assert!(!shot.permits_cut(3.9, false, AFTERMATH_SECONDS));
        // Not the 8 s live minimum: the ended story may be dropped at 4 s.
        assert!(shot.permits_cut(4., false, AFTERMATH_SECONDS));
    }
}
