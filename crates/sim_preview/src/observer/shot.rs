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
    pub(super) manual_zoom: bool,
}

impl Shot {
    pub fn start(&mut self, now: f64) {
        self.manual_zoom = false;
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
