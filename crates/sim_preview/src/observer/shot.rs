//! Wall-clock rules for cuts. Event IDs order events in the simulation log.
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
    pub fn start(&mut self, now: f64, cue: Cue) {
        self.until = now + SHOT_SECONDS;
        self.was_live = cue.live;
    }

    pub fn permits_cut(&mut self, now: f64, current: Cue, next: Cue) -> bool {
        if self.was_live && !current.live {
            self.until = self.until.max(now + AFTERMATH_SECONDS);
        }
        self.was_live = current.live;
        now >= self.until
            && next.event > current.event
            && (!current.live || (next.live && next.priority > current.priority))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holds_live_episode_and_gives_its_resolution_time_to_read() {
        let live = Cue {
            event: 1,
            priority: 2,
            live: true,
        };
        let finished = Cue {
            live: false,
            ..live
        };
        let repeat = Cue { event: 2, ..live };
        let better = Cue {
            event: 3,
            priority: 3,
            ..live
        };
        let mut shot = Shot::default();
        shot.start(0., live);
        assert!(!shot.permits_cut(7.9, live, better));
        assert!(!shot.permits_cut(20., live, repeat));
        assert!(shot.permits_cut(20., live, better));
        assert!(!shot.permits_cut(21., finished, repeat));
        assert!(!shot.permits_cut(23.9, finished, repeat));
        assert!(shot.permits_cut(24., finished, repeat));
        assert!(!shot.permits_cut(25., finished, live));
    }
}
