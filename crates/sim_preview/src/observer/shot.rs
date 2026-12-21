//! Wall-clock timing keeps shots readable even when the island runs at Max.
const SHOT_SECONDS: f64 = 8.;
const AFTERMATH_SECONDS: f64 = 3.;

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

    pub fn permits_cut(&mut self, now: f64, live: bool) -> bool {
        if self.was_live && !live {
            self.until = self.until.max(now + AFTERMATH_SECONDS);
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
        assert!(shot.permits_cut(0., false));
        shot.start(0.);
        assert!(!shot.permits_cut(7.9, true));
        assert!(shot.permits_cut(8., true));
        assert!(!shot.permits_cut(9., false));
        assert!(!shot.permits_cut(11.9, false));
        assert!(shot.permits_cut(12., false));
    }
}
