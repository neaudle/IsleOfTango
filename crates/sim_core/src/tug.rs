//! Tug of war on the green by Market walk.
//!
//! Somebody lays a rope out on the grass and waits. Whoever comes takes
//! the end with fewer hands on it, so one person may find themselves
//! against two until a friend turns up. First to two pulls. The pulls are
//! played out by `pull`: nothing about them is decided here except who
//! came, which end they took and what the island remembers of it.
use super::*;

pub mod pull;
use pull::{Build, Happening, How, MINUTE, MOST, Pull};
use std::fmt::Write;

pub const VENUE: &str = "reach-market-walk";
pub const OFFER: &str = "tug of war";
pub const ENDS: [&str; 2] = ["Sea end", "Hill end"];
/// How long whoever laid the rope out waits for someone to take the other end.
const WAIT: u64 = 25;
/// Once both ends are taken, how long they give friends to turn up.
const MUSTER: u64 = 5;
/// Three pulls and the getting up between them fit well inside this.
const PULLS: u64 = 6;
const SHOW: u64 = 2;
const SESSION: u64 = WAIT + PULLS + SHOW + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TugPhase {
    /// A rope on the grass and somebody hoping.
    Gathering,
    Pulling,
    Finished,
    /// Nobody took the other end.
    Nobody,
}

impl TugPhase {
    pub fn live(self) -> bool {
        matches!(self, Self::Gathering | Self::Pulling)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TugOfWar {
    pub room: Id,
    /// By slot, which is also the puller's index in `pull.men`.
    pub pullers: [Option<Id>; MOST],
    pub started: [u64; MOST],
    pub phase: TugPhase,
    pub phase_start: u64,
    pub deadline: u64,
    /// The minute of the rope's tick zero.
    pub opened: u64,
    pub pull: Pull,
    /// Whether an end ever let go on purpose: everybody laughed.
    let_go: bool,
    /// When somebody first took the other end.
    matched: Option<u64>,
    event: u64,
}

impl TugOfWar {
    pub fn count(&self) -> usize {
        self.pullers.iter().flatten().count()
    }

    pub fn slot(&self, i: Id) -> Option<usize> {
        self.pullers.iter().position(|&p| p == Some(i))
    }

    /// Whoever is on an end, from the rag outwards.
    pub fn end(&self, side: u8) -> Vec<Id> {
        let mut on: Vec<(u8, Id)> = (0..MOST)
            .filter(|&s| self.pull.men[s].on && self.pull.men[s].side == side)
            .filter_map(|s| Some((self.pull.men[s].place, self.pullers[s]?)))
            .collect();
        on.sort();
        on.into_iter().map(|(_, i)| i).collect()
    }

    fn set_phase(&mut self, now: u64, phase: TugPhase, minutes: u64) {
        self.phase = phase;
        self.phase_start = now;
        self.deadline = now + minutes;
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Tugs {
    pub game: Option<TugOfWar>,
    /// One rope a day.
    day: Option<u64>,
}

pub(super) fn venue(data: &Content) -> Option<Id> {
    data.rooms
        .iter()
        .position(|r| r.key == VENUE && r.outdoor && !r.private && r.rule() == Entry::Public)
}

impl Tugs {
    pub(super) fn validate(&self, data: &Content, agents: &[Agent], now: u64) -> Result<(), String> {
        let Some(g) = self.game else { return Ok(()) };
        let invalid = || "invalid tug of war in save".to_owned();
        if Some(g.room) != venue(data)
            || g.deadline <= now
            || g.phase_start > now
            || g.opened > now
            || g.count() == 0
        {
            return Err(invalid());
        }
        for (slot, puller) in g.pullers.into_iter().enumerate() {
            let Some(i) = puller else { continue };
            let a = agents.get(i).ok_or_else(invalid)?;
            if g.pullers[..slot].contains(&Some(i))
                || !g.pull.men[slot].on
                || g.phase.live()
                    && (a.room != g.room || a.act != Personal || a.start != g.started[slot] || a.end < g.deadline)
            {
                return Err(invalid());
            }
        }
        Ok(())
    }
}

/// A list of first names: "Ana", "Ana and Bo", "Ana, Bo and Cy".
fn listed(data: &Content, who: &[Id]) -> String {
    let names: Vec<&str> = who
        .iter()
        .map(|&i| data.people[i].name.split(' ').next().unwrap_or_default())
        .collect();
    match names.as_slice() {
        [] => "nobody".into(),
        [one] => (*one).into(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

impl Sim {
    pub fn tug(&self) -> Option<TugOfWar> {
        self.s.tugs.game
    }

    pub(super) fn tug_deadline(&self) -> u64 {
        // The rope is stepped a minute at a time while anyone is out there.
        self.tug().map_or(u64::MAX, |_| self.s.clock.now + 1)
    }

    pub(super) fn on_rope(&self, i: Id) -> bool {
        self.tug().is_some_and(|g| g.phase.live() && g.pullers.contains(&Some(i)))
    }

    fn green_closed_at(&self, now: u64) -> bool {
        let weather = self.weather_at(now);
        weather.precip || weather.wind_kmh >= 50
    }

    pub(super) fn tug_plan(plan: &Plan) -> bool {
        plan.act == Personal && plan.why.as_ref().is_some_and(|why| why.provider == OFFER)
    }

    pub(super) fn tug_offer(&self, i: Id) -> Option<(Id, i32, u64)> {
        let room = self.tug_venue?;
        let now = self.s.clock.now;
        let (day, minute) = (now / 1440, now % 1440);
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let game = self.tug();
        // Someone who has had the rope pointed out and said yes comes as
        // they are, whatever the hour (`pointing.rs`).
        let called = self.called_to_rope(i);
        if !called && (minute < self.leisure_hour(i)? || a.hunger >= 250 || a.fatigue >= 850 || p.dislikes == OFFER)
            || a.ill_until > now && !called
            || p.age < 9
            || self.s.data.district(a.room) != self.s.data.district(room)
            || self.green_closed_at(now)
            || game.map_or(self.s.tugs.day == Some(day), |g| {
                !g.phase.live() || g.pullers.contains(&Some(i)) || g.count() == MOST || g.pull.over
            })
        {
            return None;
        }
        let travel = self.walk_estimate(i, a.room, room)?;
        if travel > 20
            || game.map_or(minute + travel + SESSION > 1320, |g| match g.phase {
                // Worth walking over only with a pull or two still to come.
                TugPhase::Pulling => g.pull.pulls >= 2 || now + travel + 2 > g.deadline,
                _ => now + travel >= g.deadline,
            })
        {
            return None;
        }
        // A rope with one end empty wants somebody badly; a holiday on the
        // green wants everybody.
        let short = game.is_some_and(|g| g.pull.count(0) != g.pull.count(1));
        let holiday = if self.festival_on(day).is_some() { 30 } else { 0 };
        let appeal = p.social / 3
            + p.community / 4
            + holiday
            + if p.likes == OFFER { 25 } else { 0 }
            + match game {
                Some(_) if short => 70,
                Some(_) => 45,
                None => 8,
            };
        Some((room, appeal, travel))
    }

    /// What this resident's body and temper bring to the rope.
    fn tug_build(&self, i: Id) -> (Build, f32) {
        let p = &self.s.data.people[i];
        let body = &self.s.data.bodies[p.body];
        let seed = self.s.seed;
        let gift = |salt: u64, span: u64| (draw(seed, i, salt) % span) as f32 / 100.;
        let frame = match body.key.as_str() {
            "engineered-seal" => 92.,
            "engineered-dragon" => 88.,
            "engineered-wolf" => 80.,
            "engineered-lynx" => 66.,
            "engineered-otter" => 62.,
            "engineered-fox" => 60.,
            _ => 70.,
        };
        let grown = match p.age {
            ..=12 => 0.4 + 0.04 * p.age as f32,
            13..=17 => 0.85 + 0.03 * (p.age - 13) as f32,
            _ => 1.,
        };
        let broad = match p.build.as_str() {
            "broad" => 1.1,
            "narrow" => 0.92,
            _ => 1.,
        };
        let tall = match p.stature.as_str() {
            "tall" => 0.06,
            "short" => -0.06,
            _ => 0.,
        };
        let prime = match p.age {
            ..=12 => -0.2,
            13..=17 => -0.05,
            18..=45 => 0.15,
            46..=59 => 0.05,
            _ => -0.1,
        };
        let worn = (p.age.saturating_sub(55) as f32 / 30.).min(1.);
        let build = Build {
            mass: frame * grown * broad * (0.9 + gift(7101, 25)),
            height: (0.95 + tall) * grown.max(0.6),
            foot: 0.1 * grown.max(0.6),
            tail: match body.tail.as_str() {
                "thick" => 0.07,
                "slender" => 0.03,
                _ => 0.,
            },
            stride: (0.8 - 0.2 * worn) * grown.max(0.6),
            quick: 0.3 + 0.1 * worn,
            power: (0.3 + gift(7102, 50) + prime).clamp(0., 1.),
            guile: 0.15 + gift(7103, 80),
            nerve: 0.2 + gift(7104, 70),
        };
        (build, (1. - self.get(i).fatigue as f32 / 1400.).clamp(0.35, 1.))
    }

    // A walk over reserves nothing: only arriving puts hands on the rope.
    pub(super) fn take_tug_plan(&mut self, i: Id, plan: &Plan) -> bool {
        let now = self.s.clock.now;
        let Some(room) = self.tug_venue.filter(|&room| room == plan.to) else {
            self.start(i, Rest, self.get(i).room, 8);
            return true;
        };
        let here = self.get(i).room;
        if self.tug_offer(i).is_none() {
            self.start(i, Rest, here, 8);
            return true;
        }
        if here != room {
            return false;
        }
        self.start(i, Personal, room, SESSION);
        let a = self.edit(i);
        a.session = None;
        a.activity_reason = plan.why.clone().map(|reason| ActivityReason {
            hall_chair: None,
            act: Personal,
            start: now,
            reason,
        });
        let name = self.s.data.people[i].name.clone();
        let (build, wind) = self.tug_build(i);
        if let Some(mut game) = self.tug() {
            let slot = game.pullers.iter().position(Option::is_none).unwrap();
            let side = game.pull.short_end();
            game.pullers[slot] = Some(i);
            game.started[slot] = now;
            game.pull.enter(slot, side, build, wind);
            game.matched.get_or_insert(now);
            if game.phase == TugPhase::Pulling {
                let line = format!("{name} turns up at the green and takes hold of the {}.", ENDS[side as usize]);
                game.event = self.tug_event(i, "joined", line, vec![game.event]);
            }
            self.s.tugs.game = Some(game);
        } else {
            let line = format!("{name} lays a rope out on the green by Market walk and waits for takers.");
            let event = self.tug_event(i, "gathering", line, vec![]);
            self.s.tugs.day = Some(now / 1440);
            let mut pull = Pull::new(draw(self.s.seed, i, now));
            pull.wait = true;
            pull.enter(0, 0, build, wind);
            let mut pullers = [None; MOST];
            pullers[0] = Some(i);
            let mut started = [0; MOST];
            started[0] = now;
            self.s.tugs.game = Some(TugOfWar {
                room,
                pullers,
                started,
                phase: TugPhase::Gathering,
                phase_start: now,
                deadline: now + WAIT,
                opened: now,
                pull,
                let_go: false,
                matched: None,
                event,
            });
        }
        true
    }

    /// Someone walks off. The rope goes down if that leaves an end empty.
    pub(super) fn leave_tug(&mut self, i: Id) {
        if !self.on_rope(i) {
            return;
        }
        let mut game = self.tug().unwrap();
        let slot = game.slot(i).unwrap();
        game.pullers[slot] = None;
        game.pull.leave(slot);
        self.s.tugs.game = (game.count() > 0).then_some(game);
    }

    pub(super) fn update_tug(&mut self) {
        let Some(mut game) = self.tug() else {
            return;
        };
        let now = self.s.clock.now;
        let due = (now - game.opened) as u32 * MINUTE;
        let mut seen = Vec::new();
        while game.pull.tick < due {
            seen.extend(game.pull.step());
        }
        for h in seen {
            self.tug_happening(&mut game, h);
        }
        match game.phase {
            TugPhase::Gathering
                if game.pull.count(0) > 0
                    && game.pull.count(1) > 0
                    && (game.count() >= 6
                        || now >= game.deadline
                        || game.matched.is_some_and(|at| now >= at + MUSTER)) =>
            {
                game.pull.wait = false;
                let line = format!(
                    "{} against {} on the green. They take up the rope: first to two.",
                    listed(&self.s.data, &game.end(0)),
                    listed(&self.s.data, &game.end(1))
                );
                let actor = game.end(1)[0];
                game.event = self.tug_event(actor, "strain", line, vec![game.event]);
                game.set_phase(now, TugPhase::Pulling, PULLS);
            }
            TugPhase::Gathering if now >= game.deadline || self.green_closed_at(now) => {
                let actor = game.pullers.into_iter().flatten().next().unwrap();
                let line = format!(
                    "Nobody takes the other end. {} coils the rope up again.",
                    self.s.data.people[actor].name
                );
                game.event = self.tug_event(actor, "nobody", line, vec![game.event]);
                game.set_phase(now, TugPhase::Nobody, SHOW);
                self.release_pullers(game, game.deadline);
            }
            TugPhase::Pulling if game.pull.over || now >= game.deadline => {
                self.close_tug(&mut game);
            }
            TugPhase::Finished | TugPhase::Nobody if now >= game.deadline => {
                self.s.tugs.game = None;
                return;
            }
            _ => {}
        }
        self.s.tugs.game = Some(game);
    }

    fn tug_happening(&mut self, game: &mut TugOfWar, h: Happening) {
        let data = &self.s.data;
        let ends = [game.end(0), game.end(1)];
        let names = |side: u8| listed(data, &ends[side as usize]);
        let (actor, kind, line) = match h {
            Happening::Pull { side, how, ticks, caller, score: [a, b] } => {
                let Some(&lead) = ends[side as usize].first() else { return };
                let (won, lost) = (names(side), names(1 - side));
                let score = format!("{} {a}–{b} {}.", ENDS[0], ENDS[1]);
                let one = ends[side as usize].len() == 1;
                let secs = ticks / pull::TICKS;
                let line = match how {
                    How::Line => format!(
                        "{won} {} {lost} over the line {}. {score}",
                        if one { "drags" } else { "drag" },
                        if secs < 2 { "at once".to_owned() } else { format!("in {secs} seconds") }
                    ),
                    How::Time => format!("Time is called with the rag on their side: the pull goes to {won}. {score}"),
                    How::Away => format!(
                        "Hands slip, both ends finish on the grass, and the rag lies on {won}'s side: the pull is theirs. {score}"
                    ),
                    How::LetGo => {
                        game.let_go = true;
                        let who = caller
                            .and_then(|s| game.pullers[s as usize])
                            .map_or("Somebody", |i| data.people[i].name.as_str());
                        format!(
                            "With the rag nearly over, {who} shouts “Let go!” and the {} drop the rope. \
                             The pull goes to {won}, who {} leaning on it. {score}",
                            ENDS[1 - side as usize],
                            if one { "was" } else { "were" }
                        )
                    }
                };
                (lead, "pull", line)
            }
            Happening::Heap { side, winners, losers } => {
                let down = |side: u8, bits: u8| -> Vec<Id> {
                    ends[side as usize]
                        .iter()
                        .enumerate()
                        .filter(|(place, _)| bits & (1 << place) != 0)
                        .map(|(_, &i)| i)
                        .collect()
                };
                let (sat, faced) = (down(side, winners), down(1 - side, losers));
                let mut line = String::new();
                if !sat.is_empty() {
                    let all = sat.len() == ends[side as usize].len() && sat.len() > 1;
                    let _ = write!(
                        line,
                        "The rope goes slack and {} {} down hard{}.",
                        listed(data, &sat),
                        if sat.len() == 1 { "sits" } else { "sit" },
                        if all { ", the whole winning end in a heap" } else { "" }
                    );
                }
                if !faced.is_empty() {
                    let _ = write!(
                        line,
                        "{}{} {} dragged off {} feet.",
                        if line.is_empty() { "" } else { " " },
                        listed(data, &faced),
                        if faced.len() == 1 { "is" } else { "are" },
                        "their"
                    );
                }
                let Some(&actor) = sat.first().or(faced.first()) else { return };
                (actor, "heap", line)
            }
            Happening::Held => {
                let Some(&lead) = ends[0].first() else { return };
                (lead, "held", format!("Neither end can shift the other before time is called. {} against {}.", names(0), names(1)))
            }
            // Told when the rope is put away (`close_tug`).
            Happening::Settled { .. } => return,
        };
        game.event = self.tug_event(actor, kind, line, vec![game.event]);
    }

    fn close_tug(&mut self, game: &mut TugOfWar) {
        let now = self.s.clock.now;
        let [a, b] = game.pull.score;
        let ends = [game.end(0), game.end(1)];
        let Some(&actor) = ends[usize::from(b > a)].first().or(ends[0].first()).or(ends[1].first()) else {
            self.s.tugs.game = None;
            return;
        };
        let (kind, line) = if a == b {
            ("level", format!("The rope is coiled up with the ends level, {a}–{b}. Both say they would have had the next one."))
        } else {
            let side = usize::from(b > a);
            (
                "won",
                format!(
                    "The {} ({}) {} the tug of war on the green, {}–{}.",
                    ENDS[side],
                    listed(&self.s.data, &ends[side]),
                    if ends[side].len() == 1 { "takes" } else { "take" },
                    a.max(b),
                    a.min(b)
                ),
            )
        };
        game.event = self.tug_event(actor, kind, line, vec![game.event]);
        for (side, end) in ends.iter().enumerate() {
            let won = a != b && (side == 1) == (b > a);
            for &i in end {
                let lift = if won { 14 } else { -3 } + if game.let_go { 8 } else { 0 };
                let agent = self.edit(i);
                agent.emotion = (agent.emotion + lift).clamp(-1000, 1000);
                // Pulling on the same end is a thing done together.
                for &j in end {
                    if j != i {
                        let bond = self.edit(i).bonds.entry(j).or_default();
                        bond.familiar += 1;
                        bond.trust = (bond.trust + 1).min(40).max(bond.trust);
                    }
                }
            }
        }
        game.set_phase(now, TugPhase::Finished, SHOW);
        self.release_pullers(*game, game.deadline);
    }

    fn release_pullers(&mut self, game: TugOfWar, until: u64) {
        for (slot, i) in game.pullers.into_iter().enumerate() {
            let Some(i) = i else { continue };
            let a = self.get(i);
            let end = a.end;
            if a.act == Personal && a.start == game.started[slot] && end > until && self.s.clock.queue.remove(&(end, i)) {
                self.edit(i).end = until;
                self.s.clock.schedule(until, i);
            }
        }
    }

    fn tug_event(&mut self, i: Id, kind: &str, detail: String, parents: Vec<u64>) -> u64 {
        self.log(i, OFFER, kind, None, detail, Payload::TableGame, parents)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a fortnight of evenings on the green looks like:
    /// cargo test -p sim_core --lib a_fortnight_of_ropes -- --ignored --nocapture
    #[test]
    #[ignore]
    fn a_fortnight_of_ropes() {
        for (name, content) in [("village", VILLAGE), ("island", crate::EVERYONE)] {
            let mut sim = Sim::new(5, content);
            let mut seen = 0;
            for minute in 1..=14 * 1440 {
                sim.advance(minute);
                let fresh: Vec<_> = sim
                    .s
                    .events
                    .iter()
                    .filter(|e| e.id >= seen && e.system == OFFER)
                    .map(|e| (e.id, e.time, e.kind.clone(), e.detail.clone()))
                    .collect();
                for (id, t, kind, detail) in fresh {
                    seen = id + 1;
                    println!("{name} day {} {:02}:{:02} {kind}: {detail}", t / 1440, t % 1440 / 60, t % 60);
                }
            }
        }
    }

    /// Minutes at which a still would catch the rope: for taking pictures.
    #[test]
    #[ignore]
    fn minutes_with_a_rope_out() {
        let mut sim = Sim::new(5, crate::EVERYONE);
        for minute in 1..=9 * 1440 {
            sim.advance(minute);
            if let Some(g) = sim.tug().filter(|g| g.phase != TugPhase::Gathering || g.count() > 1) {
                println!(
                    "rope minute {minute} day {} {:02}:{:02} {:?} {:?} {}v{} mark {:.2} score {:?}",
                    minute / 1440,
                    minute % 1440 / 60,
                    minute % 60,
                    g.phase,
                    g.pull.stage,
                    g.pull.count(0),
                    g.pull.count(1),
                    g.pull.mark,
                    g.pull.score
                );
            }
        }
    }

    #[test]
    fn a_rope_on_the_green_is_pulled_to_a_result_the_island_records() {
        // Find an evening on which both ends are taken, whatever day that is.
        let mut sim = Sim::new(5, VILLAGE);
        let mut began = None;
        let mut saved = false;
        for minute in 1..=12 * 1440 {
            sim.advance(minute);
            let Some(game) = sim.tug() else {
                continue;
            };
            assert_eq!(game.pull.tick, (minute - game.opened) as u32 * MINUTE);
            if game.phase == TugPhase::Pulling {
                began.get_or_insert(minute);
                assert!(game.pull.count(0) >= 1 && game.pull.count(1) >= 1);
                assert!(game.pull.count(0).abs_diff(game.pull.count(1)) <= 1, "latecomers take the short end");
                if !saved {
                    // A rope under way survives a save.
                    saved = true;
                    let (state, agents) = sim.snapshot();
                    let back = Sim::restore(state, agents).unwrap();
                    assert_eq!(back.tug(), Some(game));
                }
            }
            if game.phase == TugPhase::Finished {
                let told = |kind: &str| {
                    sim.s
                        .events
                        .iter()
                        .filter(|e| e.system == OFFER && e.kind == kind && e.time >= began.unwrap())
                        .count()
                };
                assert_eq!(told("pull") + told("held"), usize::from(game.pull.pulls));
                assert_eq!(told("won") + told("level"), 1);
                assert!(game.pull.pulls >= 2 || minute >= game.phase_start);
                // Everybody is let go again when the rope is put away.
                let who: Vec<Id> = game.pullers.into_iter().flatten().collect();
                for extra in 1..=SHOW + 1 {
                    sim.advance(minute + extra);
                }
                assert!(sim.tug().is_none());
                assert!(who.iter().all(|&i| !sim.on_rope(i)));
                return;
            }
        }
        panic!("no rope was pulled to a result in twelve days (began: {began:?})");
    }
}
