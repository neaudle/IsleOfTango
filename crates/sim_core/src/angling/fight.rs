use super::{Fish, Kind, Play, Slip};
use serde::{Serialize, Deserialize};

/// One small splitmix step: the fish's own seed decides when it nibbles,
/// takes and runs, so the same fish plays the same for anyone.
pub fn roll(seed: &mut u64) -> f32 {
    *seed = seed.wrapping_add(0x9e3779b97f4a7c15);
    let mut x = *seed;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    ((x ^ (x >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// The kelp lies east of one stand and west of the next.
pub fn kelp_side(stand: u8) -> f32 {
    if stand % 2 == 0 { 1. } else { -1. }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Move {
    Dart,
    Dive,
    Leap,
}

impl Move {
    pub fn of(kind: Kind) -> Self {
        match kind {
            Kind::Char => Self::Leap,
            Kind::Cod | Kind::Flounder | Kind::Sculpin => Self::Dive,
            Kind::Greenling | Kind::Rockfish => Self::Dart,
        }
    }
}

/// The fight. One hand cranks, the other leans the rod.
///
/// A hooked fish runs out and to one side. Cranking against a run strains
/// the line; letting go gives it line and lets it go where it likes.
/// Leaning the rod against the run turns the fish: it takes less line,
/// stays out of the kelp and tires sooner. Between runs a tight line
/// leads the fish wherever the rod leans.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reel {
    skill: u32,
    crank: bool,
    aim: f32,
    reaction: u8,
    elapsed: u8,
    pub t: f32,
    /// Line off the spool, in fractions of the cast.
    pub line: f32,
    /// Part of that line lying loose between rod and fish.
    pub belly: f32,
    pub tension: f32,
    slack: f32,
    fight: f32,
    pub movement: Move,
    seed: u64,
    pub start: f32,
    pub end: f32,
    pub runs: u32,
    pub end_of_last_run: f32,
    pub last_heading: f32,
    // Sustained sideways pressure while giving line can break a run early.
    pressure: f32,
    turned: bool,
    pub(super) turns: u32,
    pub(super) caught_in_weed: bool,
    /// Where the fish is across the water, -1 to 1 along the bank.
    pub side: f32,
    /// Which way this run goes.
    pub heading: f32,
    /// 1 fresh, 0 spent.
    pub stamina: f32,
    /// Where the rod leans, -1 to 1.
    pub lean: f32,
    /// The side the kelp bed lies on.
    pub kelp: f32,
    /// Seconds the line has been in the kelp.
    fouled: f32,
    /// How well the hook was set, 0 to 1.
    pub set: f32,
    /// The strain never went into the red and the kelp never had it.
    clean: bool,
    /// A last sprint along the water's edge uses up the fish's reserves.
    #[serde(default)]
    pub bank_run: bool,
}

pub const TURN_WINDOW: f32 = 0.85;
const TELL: f32 = 0.55;
pub const SLACK: f32 = 0.1;
/// Past this the fish is in the weed.
pub const KELP: f32 = 0.8;
/// Close to the bank the bed thins out.
pub const KELP_LINE: f32 = 0.25;
/// Seconds in the kelp before the line is wound round a stalk for good.
const FOUL: f32 = 2.6;
pub const LIFT: f32 = 0.2;
const SPENT: f32 = 0.15;

impl Reel {
    /// `kelp` is the side of the bed, `set` how cleanly the strike went in.
    pub fn new(fish: &Fish, kelp: f32, set: f32) -> Self {
        let mut reel = Reel {
            skill: 50, crank: false, aim: 0., reaction: 0, elapsed: 0,
            t: 0.,
            line: 1.,
            belly: 0.,
            tension: 0.25,
            slack: 0.,
            fight: f32::from(fish.fight) / 100.,
            movement: Move::of(fish.kind),
            seed: fish.seed ^ 0x7ee1,
            start: 0.,
            end: 1.4,
            runs: 0,
            end_of_last_run: 0.,
            last_heading: 0.,
            pressure: 0.,
            turned: false,
            turns: 0,
            caught_in_weed: false,
            side: 0.,
            heading: -kelp.signum(),
            stamina: 1.,
            lean: 0.,
            kelp: kelp.signum(),
            fouled: 0.,
            set: set.clamp(0., 1.),
            clean: true,
            bank_run: false,
        };
        reel.next_run();
        reel
    }

    fn next_run(&mut self) {
        let (rest, duration) = match self.movement {
            Move::Dart => (1.2, 0.65),
            Move::Dive => (1.8, 1.25),
            Move::Leap => (1.5, 0.9),
        };
        self.start = self.end + rest + roll(&mut self.seed) * 2.;
        self.end = self.start + duration + roll(&mut self.seed) * 0.6 * self.fight;
        let pick = roll(&mut self.seed);
        self.heading = match self.movement {
            // Bottom fish know where the weed is.
            Move::Dive if pick < 0.8 => self.kelp,
            Move::Dive => -self.kelp,
            // A darting fish zigzags.
            Move::Dart if pick < 0.75 => -self.heading,
            _ => self.heading,
        };
        if self.rush_planned() {
            self.end = self.start + 1.05 + 0.25 * self.fight;
        }
        if self.spent() {
            // Nothing left: it comes in on its side.
            self.start += 600.;
            self.end += 600.;
        }
    }

    pub fn running(&self) -> bool {
        self.t >= self.start
    }

    pub fn turning(&self) -> bool {
        self.distance() > LIFT && (self.start - TELL..self.start).contains(&self.t)
    }

    // Use the same draw that picked the heading. Keep the planned direction
    // for the next zigzag and leave the sequence of future runs intact.
    fn rush_planned(&self) -> bool {
        self.movement == Move::Dart && !self.bank_run && self.seed % 5 < 2
    }

    /// A surface sprint straight at the rod. Show the warning only as
    /// the fish lines up, so it can't give away its next move at rest.
    pub fn rushing(&self) -> bool {
        self.rush_planned() && (self.turning() || self.running())
    }

    /// A run that goes somewhere along the bank.
    pub fn lateral(&self) -> bool {
        self.movement != Move::Leap && !self.rushing()
    }

    /// How far the fish has turned away to run, 0 to 1.
    pub fn bolt(&self) -> f32 {
        if self.running() {
            1.
        } else if self.turning() {
            (self.t - (self.start - TELL)) / TELL
        } else if self.runs > 0 {
            (1. - (self.t - self.end_of_last_run) / 0.35).clamp(0., 1.)
        } else {
            0.
        }
    }

    /// Which way the fish is going, or about to go, along the bank.
    pub fn heading(&self) -> f32 {
        if self.lateral() { self.heading } else { 0. }
    }

    pub fn progress(&self) -> f32 {
        ((self.t - self.start) / (self.end - self.start)).clamp(0., 1.)
    }

    // The first break for open water is the strongest. Later runs still
    // threaten the line but cost less ground, and a fish that has been
    // made to work for its line has less to give.
    fn strength(&self) -> f32 {
        self.fight * (0.3 + 0.7 * self.stamina) / (1. + 0.3 * self.runs as f32)
    }

    pub fn on_turn(&self) -> bool {
        self.turned && self.runs > 0 && self.t - self.end_of_last_run < TURN_WINDOW
    }

    pub fn recovering(&self) -> bool {
        self.runs > 0 && self.t - self.end_of_last_run < 1.15
    }

    pub fn spent(&self) -> bool {
        self.stamina < SPENT
    }

    pub fn distance(&self) -> f32 {
        self.line - self.belly
    }

    // A turned fish carries its speed back toward the rod. Even an
    // unopposed dart sometimes doubles back instead of settling.
    pub fn returning(&self) -> bool {
        self.on_turn()
            || (self.movement == Move::Dart
                && self.runs > 0
                && self.last_heading != 0.
                && self.seed & 1 == 0
                && self.t - self.end_of_last_run < 0.65)
    }

    pub fn in_kelp(&self) -> bool {
        self.side * self.kelp > KELP && self.distance() > KELP_LINE
    }

    /// How close the line is to being wound into the kelp, 0 to 1.
    pub fn fouling(&self) -> f32 {
        (self.fouled / FOUL).clamp(0., 1.)
    }

    pub fn clean(&self) -> bool {
        self.clean
    }

    pub fn grace(&self) -> f32 {
        (2.6 - 1.2 * self.fight) * (0.7 + 0.6 * self.set)
    }

    /// How close the hook is to shaking loose, 0 to 1.
    pub fn loosening(&self) -> f32 {
        (self.slack / self.grace()).clamp(0., 1.)
    }

    pub fn step(&mut self, dt: f32, reeling: bool, lean: f32) -> Option<Play> {
        // In shallow water a strong fish can see the bank. Trade the
        // next deep run for a single crosswise dash. Leave enough water
        // to show the turn even if the angler keeps winding. A good
        // earlier turn can carry it straight through this stretch.
        if self.lateral() && !self.bank_run && !self.recovering()
            && !self.running() && !self.turning() && !self.in_kelp()
            && self.belly == 0. && (0.32..=0.43).contains(&self.distance())
            && self.fight * self.stamina > 0.29
        {
            self.bank_run = true;
            // Break across the cast toward cover, or back into open
            // water if already on the weed side.
            self.heading = if self.side * self.kelp > 0.18 { -self.kelp } else { self.kelp };
            self.start = self.t + TELL;
            self.end = self.start + 0.95 + 0.35 * self.stamina;
        }
        // The last fifth is a lift over shingle. Don't start another
        // dash once the fish is hanging from the rod.
        if !self.running() && self.distance() <= LIFT {
            self.start += dt;
            self.end += dt;
        }
        self.t += dt;
        self.lean = lean.clamp(-1., 1.);
        // Give line and brace against the pull. The fish pivots around the
        // hook once it has worked against the rod for long enough. Slack,
        // cranking or leaning with it lets it straighten out again.
        let mut turned = false;
        if self.running() && self.lateral() && self.t < self.end {
            let brace = (-self.lean * self.heading).max(0.);
            let purchase = ((self.tension - SLACK) / 0.2).clamp(0., 1.);
            if !reeling && brace > 0.45 && !self.in_kelp() {
                self.pressure += dt * brace * purchase;
            } else {
                self.pressure = (self.pressure - dt * 2.).max(0.);
            }
            if self.pressure >= 0.18 + 0.22 * self.strength() {
                turned = true;
                self.end = self.t;
                self.stamina = (self.stamina - 0.18).max(0.);
            }
        }
        if self.t >= self.end {
            if self.bank_run {
                self.stamina = 0.;
                self.bank_run = false;
            }
            self.last_heading = self.heading();
            self.turned = turned;
            self.turns += u32::from(turned);
            self.pressure = 0.;
            self.end_of_last_run = self.end;
            self.runs += 1;
            self.next_run();
        }
        let f = if self.bank_run {
            self.fight * self.stamina
        } else {
            self.strength()
        };
        let running = self.running();
        let lateral = running && self.lateral();
        // 1 with the rod hard against the run, -1 following it.
        let against = if lateral { -self.lean * self.heading } else { 0. };
        let turn = against.max(0.);
        let tight = ((self.tension - SLACK) / 0.3).clamp(0., 1.);
        // A burst of speed as the fish straightens out, then a glide.
        // Keeping the crank down brakes the run at the cost of strain.
        let surge = (self.progress() * std::f32::consts::PI).sin().max(0.);
        let outward = if self.bank_run { 0.11 } else { 0.25 };
        let drag = (0.035 + outward * f) * (0.4 + surge) * (1. - 0.4 * turn * tight);
        let reel_in = if self.spent() { -0.3 } else { -0.16 * (1.1 - 0.4 * f) };
        let rush = running && self.rushing();
        let sprint = 0.18 + (0.17 + 0.09 * f) * surge;
        let (rate, mut tension) = match (running, self.movement, reeling) {
            // Wind fast to match the fish. A pause leaves a loop to
            // recover even after the sprint has finished.
            (_, _, true) if rush => (-sprint - 0.03, -0.06),
            (_, _, false) if rush => (0., -1.2),
            // A jumping char comes toward the bank. Pick up line before it splashes down.
            (true, Move::Leap, true) => (-0.25, 0.04),
            (true, Move::Leap, false) => (0., -0.95),
            (true, _, true) => (drag * 0.23, 0.1 + 1.02 * f),
            // Side strain holds the line tight without the crank.
            (true, _, false) => (drag, -0.3 + 0.24 * against),
            (false, _, true) if self.on_turn() => (-0.38, 0.04),
            (false, _, true) if self.recovering() => (-0.24, 0.12),
            (false, _, true) => (reel_in, 0.06 + 0.3 * f),
            (false, _, false) => (0.008, -0.55),
        };
        let mut change = rate * dt;
        let fouled = self.in_kelp();
        // Separate what the spool takes up from what the fish swims.
        // A late hand has to wind the loop off the surface before it
        // can lead the fish again. A new run can pull it straight too.
        let jump = running && self.movement == Move::Leap;
        let inward = if rush {
            sprint
        } else if jump {
            0.22
        } else if self.returning() {
            let age = self.t - self.end_of_last_run;
            (if self.on_turn() { 0.31 } else { 0.24 }) * (age * 5.).min(1.)
        } else {
            0.
        };
        if !fouled && (inward > 0. || self.belly > 0.) {
            let old = self.belly;
            // Don't swim onto dry land. Only the angler can lift a catch.
            let swim = (inward * dt).min((self.distance() - LIFT).max(0.));
            if reeling && old > 0. {
                // The handle spins freely while taking up the loop.
                let wind = if rush { 0.7 } else { 0.46 };
                change = change.min(-wind * dt);
            }
            let wound = (-change).max(0.);
            let payout = if lateral { drag * dt } else { 0. };
            self.belly = (old + swim - wound - payout).max(0.);
            if old > 0. {
                // Outward motion first uses loose line, then pays out.
                change = (payout - old).max(0.) - wound;
            }
            if self.belly > 0. {
                tension = -1.8;
            } else if old > 0. {
                tension = 0.65;
            }
        }
        if fouled {
            self.fouled += dt;
            self.caught_in_weed |= self.fouled >= 0.5;
            self.clean = false;
            if reeling {
                // Nothing comes through the weed, and the stalks saw at the line.
                change = change.max(0.);
                tension = tension.max(0.4);
            }
        } else {
            self.fouled = (self.fouled - dt * 0.4).max(0.);
        }
        // Where the fish goes along the bank.
        let across = if lateral {
            let speed = if self.bank_run { 0.67 + 0.4 * f } else { 0.28 + 0.3 * f };
            self.heading * speed * (0.3 + surge) * (1. - 0.8 * turn * tight.max(0.35))
                * if against < 0. { 1.25 } else { 1. }
        } else if running {
            0.
        } else {
            // A tight line leads a resting fish; a slack one leads nothing.
            self.lean * 0.45 * tight.max(if fouled { 0.6 } else { 0.15 })
        };
        self.side = (self.side + across * dt).clamp(-1., 1.);
        // Work done against the rod is what tires it.
        let work = if running { 0.1 + 0.32 * turn } else if reeling { 0.05 } else { 0.01 };
        self.stamina = (self.stamina - dt * work * tight / (0.5 + 1.5 * self.fight)).max(0.);
        self.line = (self.line + change).min(1.);
        // Once the loop closes the rod loads quickly again.
        if reeling && self.belly == 0. && self.tension < SLACK {
            tension = tension.max(0.85);
        }
        self.tension = (self.tension + tension * dt).max(0.);
        if self.belly > 0. {
            self.tension = self.tension.min((0.65 - 14. * self.belly).max(0.));
        }
        if self.tension > 0.8 {
            self.clean = false;
        }
        if self.tension < SLACK {
            // Swimming toward the rod already puts loose line in the
            // water. Keep the extra shake penalty for jumps and side runs.
            self.slack += dt * if running && !rush && !reeling { 2. } else { 1. };
        } else {
            self.slack = (self.slack - dt * 0.5).max(0.);
        }
        if self.tension >= 1. || self.fouled > FOUL {
            Some(Play::Lost(Slip::Snapped))
        } else if self.slack > self.grace() {
            Some(Play::Lost(Slip::Slack))
        } else if self.line <= 0. {
            Some(Play::Landed)
        } else {
            None
        }
    }
}

impl Reel {
    pub(super) fn resident(&mut self, skill: u32) {
        self.skill = skill.min(100);
    }

    /// Take over at the visible instant. If the fight has already ended in
    /// this minute, leave the last playable instant for the player's hand.
    pub(super) fn intercept(&mut self, fraction: f32) {
        let end = (fraction.clamp(0., 1.) * 60.).round() as u8;
        for tick in self.elapsed..end {
            let mut next = *self;
            if next.fish_for((tick + 1) as f32 / 60.).is_some() {
                break;
            }
            next.elapsed = tick + 1;
            *self = next;
        }
        self.reaction = 0;
    }

    /// Two seconds of fighting per island minute. The camera can play
    /// any prefix of the same decisions without advancing island time.
    pub fn fish_for(&mut self, fraction: f32) -> Option<Play> {
        for _ in self.elapsed..(fraction.clamp(0., 1.) * 60.).round() as u8 {
            if self.reaction == 0 {
                // Learners keep winding for longer before checking the rod.
                // A practised hand can anticipate the run from the turn.
                // A faint set transmits less warning through the rod.
                let skill = (self.skill as f32 * 0.01 - (1. - self.set) * self.fight * 0.5).max(0.25);
                self.reaction = (5. + 30. * (1. - skill)) as u8;
                let pull = self.lateral() && (self.running() || (self.turning() && skill >= 0.65));
                self.aim = if self.in_kelp() {
                    -self.kelp
                } else if pull {
                    -self.heading * skill
                } else if self.side * self.kelp > 0.3 {
                    -self.kelp * skill
                } else {
                    0.
                };
                let chase = self.rushing() && !self.in_kelp()
                    && (self.running() || skill >= 0.65) && self.tension < 0.85;
                self.crank = chase
                    || self.tension < 0.16 || self.belly > 0.
                    || (!self.in_kelp() && !pull && self.tension < 0.72);
            }
            self.reaction -= 1;
            let lean = self.lean + (self.aim - self.lean).clamp(-0.15, 0.15);
            if let Some(end) = self.step(1. / 30., self.crank, lean) {
                return Some(end);
            }
        }
        self.elapsed = 0;
        None
    }
}
