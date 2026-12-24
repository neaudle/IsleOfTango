//! An outdoor score challenge with a sign-up bench and room for a spectator.
//!
//! Two residents take turns at the boards, three throws a turn and three
//! turns each. A throw lands at a real point on the board, in centimetres
//! from the bull: the bull scores 3, the red square 2, the rest of the board
//! 1 and anything past the edge nothing. How tightly someone groups their
//! throws is their own: an aptitude they were born with, practice (every
//! throw they have ever made counts), and the wind on the day.
//!
//! The observer may take one player's throws ([`Sim::take_throws`]). When
//! that player's turn comes the range waits a couple of minutes for
//! [`Sim::range_play`]; left unanswered, the resident throws for themselves.
use super::*;
use crate::dialogue::Line;

pub const VENUE: &str = "reach-target-range";
pub const OFFER: &str = "target range";
const WAIT: u64 = 32;
const TURN: u64 = 7;
const TURNS: usize = 6;
const SHOW: u64 = 12;
const SESSION: u64 = WAIT + TURN * TURNS as u64 + SHOW;
const CLOSE: u64 = 1320;
/// Minutes a turn waits for the observer's hand before the resident throws.
const PATIENCE: u8 = 2;
/// Throws in one turn.
pub const THROWS: usize = 3;
/// Half-widths of the bull, the red square and the board, in centimetres.
pub const BULL: i32 = 17;
pub const RED: i32 = 40;
pub const BOARD: (i32, i32) = (82, 74);

/// Where one throw landed, in centimetres right of and above the bull.
pub type Mark = (i8, i8);

/// What a throw that landed here scores: 3 the bull, 2 the red, 1 the
/// board, 0 past the edge.
pub fn ring(mark: Mark) -> u8 {
    let (x, y) = (i32::from(mark.0).abs(), i32::from(mark.1).abs());
    if x <= BULL && y <= BULL {
        3
    } else if x <= RED && y <= RED {
        2
    } else if x <= BOARD.0 && y <= BOARD.1 {
        1
    } else {
        0
    }
}

/// "the bull", "the red", "the board", "wide".
pub fn ring_word(score: u8) -> &'static str {
    match score {
        3 => "the bull",
        2 => "the red",
        1 => "the outer",
        _ => "wide",
    }
}

/// A turn in words: "bull, red and wide".
pub fn turn_words(marks: [Mark; THROWS]) -> String {
    let w = marks.map(|m| ring_word(ring(m)).trim_start_matches("the "));
    format!("{}, {} and {}", w[0], w[1], w[2])
}

/// One resident's life at the boards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RangeLog {
    pub throws: u32,
    pub bulls: u32,
    pub games: u32,
    pub wins: u32,
    /// The most they have scored in one game (27 is every throw in the bull).
    pub best: u8,
    /// Turns with all three in the bull.
    pub cleared: u32,
}

const CLEARED: [&str; 5] = [
    "Three in the bull. Did you see that?",
    "Three arrows, one bull. Count them!",
    "I'm not shooting again today. It can't get better than that.",
    "All three! Somebody write that down.",
    "I don't know how I did that, and I'm not going to ask.",
];
const CLEARED_REPLY: [&str; 5] = [
    "I saw it. I wish I hadn't.",
    "Show-off.",
    "Do that again and I'm going home.",
    "Well. That's me told.",
    "You've been practising without me.",
];
const WIDE: [&str; 5] = [
    "Where did that one even go?",
    "The wind took it. All three of them.",
    "I was aiming at the target, I promise.",
    "Nobody saw that. Agreed?",
    "My fingers are cold. That's all that was.",
];
const WIDE_REPLY: [&str; 5] = [
    "The fence felt that one.",
    "I'll fetch them. You've suffered enough.",
    "It's a big target, you know.",
    "I saw nothing. Nothing at all.",
    "Keep that up and I might even win.",
];
const WON: [&str; 5] = [
    "Good game. Same again next week?",
    "I'll take that.",
    "You had me worried at the end there.",
    "Don't look at me like that. You'd have grinned too.",
    "That one goes on the wall.",
];
const LOST: [&str; 5] = [
    "Rematch. I want a rematch.",
    "Next time the wind's on my side.",
    "You got lucky. Again.",
    "Fine. Well shot. I mean it, mostly.",
    "I had you until the last turn.",
];
const TIED: [&str; 3] = [
    "A tie. We'll have to settle it another day.",
    "Level. I can live with level.",
    "Neither of us goes home happy, then.",
];

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct RangeVisit {
    pub room: Id,
    pub players: [Option<Id>; 2],
    pub spectator: Option<Id>,
    pub scores: [u8; 2],
    pub turns: usize,
    pub deadline: u64,
    pub result: Option<RangeResult>,
    /// Where the three throws of the latest turn landed, and whose they were
    /// (slot 0 the host, 1 the guest).
    #[serde(default)]
    pub marks: Option<([Mark; THROWS], u8)>,
    /// The turn that is due waits for the observer's hand.
    #[serde(default)]
    pub waiting: bool,
    #[serde(default)]
    waited: u8,
    started: [u64; 2],
    spectator_start: u64,
    event: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RangeResult {
    Closed,
    Interrupted,
    Finished,
    Alone,
}

impl RangeResult {
    pub fn text(self) -> &'static str {
        match self {
            Self::Closed => "Range closed",
            Self::Interrupted => "Outing interrupted",
            Self::Finished => "Round finished",
            Self::Alone => "Nobody joined",
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct RangeState {
    visit: Option<RangeVisit>,
    attendance: BTreeMap<Id, u64>,
    rivalry: BTreeMap<Id, (Id, u64)>,
    #[serde(default)]
    logs: BTreeMap<Id, RangeLog>,
}

impl RangeState {
    pub(super) fn validate(
        &self,
        data: &Content,
        agents: &[Agent],
        now: u64,
    ) -> Result<(), String> {
        if let Some(g) = self.visit
            && (g.deadline <= now
                || g.players[0].is_none()
                || g.players[0] == g.players[1]
                || g.turns > TURNS
                || (g.result.is_none() && g.turns == TURNS)
                || (g.players[1].is_none() && (g.turns != 0 || g.spectator.is_some()))
                || (g.spectator.is_some() && g.players.contains(&g.spectator))
                || !data.rooms.get(g.room).is_some_and(|room| room.key == VENUE)
                || g.players
                    .into_iter()
                    .chain([g.spectator])
                    .flatten()
                    .any(|i| i >= agents.len()))
        {
            return Err("invalid target range visit in save".into());
        }
        Ok(())
    }
}

impl Sim {
    pub fn range_visit(&self) -> Option<RangeVisit> {
        self.s.target_range.visit
    }

    /// The two at the boards while a round is on or waiting for company.
    pub fn range_players(&self) -> Vec<Id> {
        self.range_visit()
            .filter(|g| g.result.is_none())
            .map_or(vec![], |g| g.players.into_iter().flatten().collect())
    }

    /// At the boards in a round that is on or waiting for company.
    pub(super) fn at_range(&self, i: Id) -> bool {
        self.range_visit()
            .is_some_and(|g| g.result.is_none() && g.players.contains(&Some(i)))
    }

    /// Whose three throws are next, once two are playing.
    pub fn range_turn(&self) -> Option<Id> {
        let g = self.range_visit().filter(|g| g.result.is_none())?;
        g.players[1]?;
        g.players[g.turns % 2]
    }

    pub fn throwing_log(&self, i: Id) -> RangeLog {
        self.s.target_range.logs.get(&i).copied().unwrap_or_default()
    }

    /// How good an arm this resident has, 10 to 90: what they were born
    /// with, and a point for every three throws they have ever made.
    pub fn range_skill(&self, i: Id) -> u32 {
        let born = 10 + (draw(self.s.seed, i, 51_977) % 31) as u32;
        born + (self.throwing_log(i).throws / 3).min(50)
    }

    /// How widely this resident's throws scatter today, in centimetres:
    /// the arm, and the wind across the range.
    pub fn range_spread(&self, i: Id) -> f32 {
        let wind = self.weather_at(self.s.clock.now).wind_kmh as f32;
        let skill = (self.range_skill(i) + self.steady_bonus()) as f32;
        (42. - 0.3 * skill) * (1. + wind / 140.)
    }

    /// Three throws by the resident's own arm.
    fn own_throws(&self, i: Id, now: u64) -> [Mark; THROWS] {
        let spread = self.range_spread(i);
        let unit = |salt: u64| {
            // Three uniform draws summed: near enough a bell, deviation 1.
            let u = |k: u64| (draw(self.s.seed, i, now * 31 + salt * 7 + k) % 10_000) as f32 / 10_000.;
            (u(1) + u(2) + u(3) - 1.5) * 2.
        };
        std::array::from_fn(|k| {
            let k = k as u64 * 2;
            let at = |salt| (unit(salt) * spread).clamp(-127., 127.) as i8;
            (at(k), at(k + 1))
        })
    }

    /// Whose throws the observer has taken.
    pub fn range_hand(&self) -> Option<Id> {
        self.range_hand
    }

    /// The player whose turn waits on the observer right now.
    pub fn range_waiting(&self) -> Option<Id> {
        let g = self.range_visit()?;
        (g.waiting && g.result.is_none())
            .then_some(self.range_hand)
            .flatten()
    }

    /// The observer takes this player's throws for the rest of the round.
    pub fn take_throws(&mut self, i: Id) -> Result<(), String> {
        if !self.range_players().contains(&i) {
            return Err("They are not shooting a round just now.".into());
        }
        self.range_hand = Some(i);
        Ok(())
    }

    /// The observer steps back: the resident throws for themselves.
    pub fn drop_throws(&mut self) {
        self.range_hand = None;
        if let Some(g) = &mut self.s.target_range.visit {
            g.waiting = false;
            g.waited = 0;
        }
    }

    /// The observer's three throws for the turn that is waiting.
    pub fn range_play(&mut self, i: Id, marks: [Mark; THROWS]) -> Result<(), String> {
        let Some(mut g) = self.range_visit().filter(|g| g.waiting && g.result.is_none()) else {
            return Err("It is not their turn to shoot.".into());
        };
        if self.range_hand != Some(i) || self.range_turn() != Some(i) {
            return Err("It is not their turn to shoot.".into());
        }
        g.waiting = false;
        g.waited = 0;
        self.play_turn(g, marks);
        Ok(())
    }

    fn range_line(&self, i: Id, salt: u64, lines: &[&str]) -> String {
        let turn = u64::from(self.throwing_log(i).throws);
        lines[((draw(self.s.seed, i, salt) + turn) % lines.len() as u64) as usize].to_string()
    }

    pub(super) fn range_deadline(&self) -> u64 {
        self.range_visit().map_or(u64::MAX, |visit| visit.deadline)
    }

    fn range_closed(&self, now: u64) -> bool {
        let weather = self.weather_at(now);
        !(600..CLOSE).contains(&(now % 1440)) || weather.precip || weather.wind_kmh >= 45
    }

    pub(super) fn range_offer(&self, i: Id) -> Option<(Id, i32, u64)> {
        let room = self.range_venue?;
        let now = self.s.clock.now;
        let day = now / 1440;
        let minute = now % 1440;
        let a = self.get(i);
        let p = &self.s.data.people[i];
        if self.range_closed(now)
            || self.s.target_range.attendance.get(&i) == Some(&day)
            || p.machine.is_some()
            || !(self.free_daytime(i, minute) || minute >= self.leisure_hour(i)?)
            || a.hunger >= 210
            || a.fatigue >= 800
            || a.ill_until > now
            || self.s.data.district(a.room) != self.s.data.district(room)
        {
            return None;
        }
        let travel = self.walk_estimate(i, a.room, room)?;
        let appeal = match self.range_visit() {
            None if p.social >= 45 && minute + travel + SESSION <= CLOSE => 26,
            Some(g)
                if g.result.is_none() && g.players[1].is_none() && now + travel < g.deadline =>
            {
                let rematch = self
                    .s
                    .target_range
                    .rivalry
                    .get(&i)
                    .is_some_and(|&(peer, prior)| {
                        Some(peer) == g.players[0] && day.saturating_sub(prior) <= 7
                    });
                if rematch { 80 } else { 62 }
            }
            Some(g)
                if g.result.is_none()
                    && g.players[1].is_some()
                    && g.spectator.is_none()
                    && now + travel + TURN < g.deadline + (TURNS - g.turns - 1) as u64 * TURN =>
            {
                38
            }
            _ => return None,
        };
        (travel <= 20).then_some((room, appeal + p.social / 4, travel))
    }

    pub(super) fn take_range_plan(&mut self, i: Id, plan: &Plan) -> bool {
        let now = self.s.clock.now;
        let here = self.get(i).room;
        if !self
            .range_offer(i)
            .is_some_and(|(room, _, _)| room == plan.to)
        {
            if self.range_closed(now) {
                self.range_event(
                    i,
                    "closed",
                    None,
                    format!(
                        "{} finds the range closed and takes a quiet break.",
                        self.s.data.people[i].name
                    ),
                    vec![],
                );
            }
            self.start(i, Rest, here, 12);
            return true;
        }
        if here != plan.to {
            return false;
        }
        let name = self.s.data.people[i].name.clone();
        let mut visit = if let Some(visit) = self.range_visit() {
            visit
        } else {
            let event = self.range_event(
                i,
                "signed up",
                None,
                format!("{name} signs up at the target range and waits for company."),
                vec![],
            );
            RangeVisit {
                room: here,
                players: [None; 2],
                spectator: None,
                scores: [0; 2],
                turns: 0,
                deadline: now + WAIT,
                result: None,
                marks: None,
                waiting: false,
                waited: 0,
                started: [0; 2],
                spectator_start: 0,
                event,
            }
        };
        let duration = if let Some(slot) = visit.players.iter().position(Option::is_none) {
            visit.players[slot] = Some(i);
            visit.started[slot] = now;
            if slot == 1 {
                let host = visit.players[0].unwrap();
                visit.deadline = now + TURN;
                visit.event = self.range_event(
                    i,
                    "started",
                    Some(host),
                    format!(
                        "{name} joins {} at the target range.",
                        self.s.data.people[host].name
                    ),
                    vec![visit.event],
                );
            }
            if slot == 0 {
                SESSION
            } else {
                TURN * TURNS as u64 + SHOW
            }
        } else {
            visit.spectator = Some(i);
            visit.spectator_start = now;
            visit.deadline - now + (TURNS - visit.turns - 1) as u64 * TURN + SHOW
        };
        self.start(i, Personal, here, duration);
        let a = self.edit(i);
        a.session = None;
        a.activity_reason = plan.why.clone().map(|reason| ActivityReason {
            hall_chair: None,
            act: Personal,
            start: now,
            reason,
        });
        self.s.target_range.attendance.insert(i, now / 1440);
        self.s.target_range.visit = Some(visit);
        true
    }

    fn range_event(
        &mut self,
        i: Id,
        kind: &str,
        peer: Option<Id>,
        detail: String,
        parents: Vec<u64>,
    ) -> u64 {
        self.log(i, OFFER, kind, peer, detail, Payload::TargetRange, parents)
    }

    pub(super) fn update_range(&mut self) {
        let Some(mut g) = self.range_visit() else {
            self.range_hand = None;
            return;
        };
        let now = self.s.clock.now;
        if self.range_hand.is_some_and(|i| !g.players.contains(&Some(i))) {
            self.range_hand = None;
        }
        if g.result.is_some() {
            if now >= g.deadline {
                self.s.target_range.visit = None;
            }
            return;
        }
        if g.spectator.is_some_and(|i| {
            let a = self.get(i);
            a.act != Personal || a.room != g.room || a.start != g.spectator_start
        }) {
            g.spectator = None;
            self.s.target_range.visit = Some(g);
        }
        let host = g.players[0].unwrap();
        let interrupted = g.players.iter().enumerate().any(|(slot, player)| {
            player.is_some_and(|i| {
                let a = self.get(i);
                a.act != Personal || a.room != g.room || a.start != g.started[slot]
            })
        });
        let result = if self.range_closed(now) {
            RangeResult::Closed
        } else if interrupted {
            RangeResult::Interrupted
        } else if now < g.deadline {
            return;
        } else if let Some(guest) = g.players[1] {
            let player = [host, guest][g.turns % 2];
            if self.range_hand == Some(player) && g.waited < PATIENCE {
                // The observer has this arm: give them a moment to throw.
                g.waited += 1;
                g.waiting = true;
                g.deadline = now + 1;
                self.s.target_range.visit = Some(g);
                return;
            }
            g.waiting = false;
            g.waited = 0;
            let marks = self.own_throws(player, now);
            self.play_turn(g, marks);
            return;
        } else {
            RangeResult::Alone
        };
        self.range_event(
            host,
            "ended",
            g.players[1],
            format!(
                "{}. {} sets the outing aside for a quiet break.",
                result.text(),
                self.s.data.people[host].name
            ),
            vec![g.event],
        );
        self.close_range(g, result);
    }

    /// One turn of three throws, by whoever's arm: score it, say what is
    /// worth saying, and either hand over or finish the round.
    fn play_turn(&mut self, mut g: RangeVisit, marks: [Mark; THROWS]) {
        let now = self.s.clock.now;
        let host = g.players[0].unwrap();
        let guest = g.players[1].unwrap();
        let slot = g.turns % 2;
        let (player, other) = ([host, guest][slot], [guest, host][slot]);
        let scores = marks.map(ring);
        let total: u8 = scores.iter().sum();
        let before = g.scores;
        g.scores[slot] += total;
        g.turns += 1;
        g.marks = Some((marks, slot as u8));
        let log = self.s.target_range.logs.entry(player).or_default();
        log.throws += THROWS as u32;
        log.bulls += scores.iter().filter(|&&s| s == 3).count() as u32;
        let name = |i: Id| self.s.data.people[i].name.clone();
        let (me, them) = (name(player), name(other));
        let (first, second) = (name(host), name(guest));
        let bench = g.spectator.map(name);
        if total == 9 {
            self.s.target_range.logs.entry(player).or_default().cleared += 1;
            let witness = bench
                .as_ref()
                .map_or_else(String::new, |n| format!(" {n} saw it from the bench."));
            let event = self.range_event(
                player,
                "cleared the board",
                Some(other),
                format!(
                    "{me} put all three arrows in the bull at the target range, with {them} waiting to shoot.{witness}"
                ),
                vec![g.event],
            );
            let said = vec![
                Line { who: player, text: self.range_line(player, 51_981, &CLEARED) },
                Line { who: other, text: self.range_line(other, 51_983, &CLEARED_REPLY) },
            ];
            if let Some(e) = self.s.event_mut(event) {
                e.said = said;
            }
            self.remember(player, event, "I put three in the bull at the range.".into());
            self.remember(other, event, format!("I watched {me} put three in the bull."));
        } else if total == 0 {
            let event = self.range_event(
                player,
                "missed the board",
                Some(other),
                format!("{me} sent all three arrows wide at the target range."),
                vec![g.event],
            );
            let said = vec![
                Line { who: player, text: self.range_line(player, 51_985, &WIDE) },
                Line { who: other, text: self.range_line(other, 51_987, &WIDE_REPLY) },
            ];
            if let Some(e) = self.s.event_mut(event) {
                e.said = said;
            }
        }
        if g.turns < TURNS {
            g.deadline = now + TURN;
            self.s.target_range.visit = Some(g);
            return;
        }
        let [a, b] = g.scores;
        // The last turn was the guest's: did it turn the round over?
        let turned = before[1] <= before[0] && b > a;
        let (reaction, said) = match a.cmp(&b) {
            std::cmp::Ordering::Equal => (
                "Nobody won it, and they laughed about settling it another day".to_string(),
                vec![Line { who: host, text: self.range_line(host, 51_989, &TIED) }],
            ),
            order => {
                let (win, lose, w, l) = if order == std::cmp::Ordering::Greater {
                    (host, guest, &first, &second)
                } else {
                    (guest, host, &second, &first)
                };
                (
                    if turned {
                        format!("{w} won it with the last three arrows, and {l} wants a rematch")
                    } else {
                        format!("{w} won it, and {l} wants a rematch")
                    },
                    vec![
                        Line { who: lose, text: self.range_line(lose, 51_991, &LOST) },
                        Line { who: win, text: self.range_line(win, 51_993, &WON) },
                    ],
                )
            }
        };
        let witness = bench
            .as_ref()
            .map_or_else(String::new, |n| format!(" {n} watched from the bench."));
        let event = self.range_event(
            host,
            "finished",
            Some(guest),
            format!(
                "{first} and {second} played to {a}–{b} at the target range. {reaction}.{witness}"
            ),
            vec![g.event],
        );
        if let Some(e) = self.s.event_mut(event) {
            e.said = said;
        }
        for (i, peer, mine, theirs) in [(host, guest, a, b), (guest, host, b, a)] {
            self.s.target_range.rivalry.insert(i, (peer, now / 1440));
            let log = self.s.target_range.logs.entry(i).or_default();
            log.games += 1;
            log.wins += u32::from(mine > theirs);
            log.best = log.best.max(mine);
            let agent = self.edit(i);
            agent.emotion = (agent.emotion + 8).min(1000);
            let bond = agent.bonds.entry(peer).or_default();
            bond.familiar += 1;
            if bond.cause == 0 {
                bond.cause = event;
            }
        }
        self.close_range(g, RangeResult::Finished);
    }

    /// The round is over, by the last throw or otherwise: hold the result up
    /// for a while and let everyone go.
    fn close_range(&mut self, mut g: RangeVisit, result: RangeResult) {
        let now = self.s.clock.now;
        self.range_hand = None;
        g.waiting = false;
        g.result = Some(result);
        g.deadline = now + SHOW;
        for (player, started) in g
            .players
            .into_iter()
            .zip(g.started)
            .chain([(g.spectator, g.spectator_start)])
        {
            if let Some(i) = player {
                let a = self.get(i);
                let end = a.end;
                if a.act == Personal
                    && a.room == g.room
                    && a.start == started
                    && (result != RangeResult::Finished || end > g.deadline)
                    && self.s.clock.queue.remove(&(end, i))
                {
                    if result == RangeResult::Finished {
                        self.edit(i).end = g.deadline;
                        self.s.clock.schedule(g.deadline, i);
                    } else {
                        self.start(i, Rest, g.room, SHOW);
                    }
                }
            }
        }
        self.s.target_range.visit = Some(g);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rings() {
        assert_eq!(ring((0, 0)), 3);
        assert_eq!(ring((17, -17)), 3);
        assert_eq!(ring((18, 0)), 2);
        assert_eq!(ring((-40, 40)), 2);
        assert_eq!(ring((41, 0)), 1);
        assert_eq!(ring((82, 74)), 1);
        assert_eq!(ring((0, 75)), 0);
        assert_eq!(ring((-83, 0)), 0);
        assert_eq!(turn_words([(0, 0), (30, 0), (120, 0)]), "bull, red and wide");
    }

    /// Runs until two are playing and returns whoever throws next.
    fn round(sim: &mut Sim) -> Id {
        while sim.range_turn().is_none() {
            assert!(sim.s.clock.now < 6 * 1440, "no round in six days");
            sim.advance(sim.s.clock.now + 1);
        }
        sim.range_turn().unwrap()
    }

    /// The observer takes a player's throws: the range waits for them, the
    /// three throws they send are the ones scored, and a turn left
    /// unanswered is thrown by the resident.
    #[test]
    fn by_hand() {
        let mut sim = Sim::new(42, crate::ISLAND);
        let who = round(&mut sim);
        assert!(sim.take_throws(usize::MAX - 1).is_err());
        sim.take_throws(who).unwrap();
        assert!(sim.range_play(who, [(0, 0); 3]).is_err(), "not due yet");
        while sim.range_waiting().is_none() {
            sim.advance(sim.s.clock.now + 1);
        }
        let g = sim.range_visit().unwrap();
        let slot = g.players.iter().position(|&p| p == Some(who)).unwrap();
        let before = g.scores[slot];
        let throws = sim.throwing_log(who).throws;
        sim.range_play(who, [(0, 0), (3, -5), (10, 10)]).unwrap();
        let g = sim.range_visit().unwrap();
        assert_eq!(g.scores[slot], before + 9);
        assert_eq!(g.marks, Some(([(0, 0), (3, -5), (10, 10)], slot as u8)));
        assert_eq!(sim.throwing_log(who).throws, throws + 3);
        assert_eq!(sim.throwing_log(who).cleared, 1);
        assert!(sim.range_waiting().is_none());
        let e = sim.s.events.iter().rev().find(|e| e.kind == "cleared the board").unwrap();
        assert_eq!(e.said.len(), 2);
        // The next turn of theirs is never answered: they throw themselves,
        // and the round still ends.
        let turns = g.turns;
        let mut waited = 0;
        while sim.range_visit().is_some_and(|g| g.result.is_none()) {
            sim.advance(sim.s.clock.now + 1);
            waited += u32::from(sim.range_waiting().is_some());
        }
        assert!(waited > 0 && waited <= 2 * u32::from(PATIENCE), "{waited}");
        let g = sim.range_visit().unwrap();
        assert_eq!(g.result, Some(RangeResult::Finished), "after turn {turns}");
        assert_eq!(sim.range_hand(), None);
        assert!(sim.audit().is_empty());
    }

    /// Reading aid: every round of eight days on five seeds.
    #[test]
    #[ignore]
    fn rounds() {
        for seed in [42, 3, 5, 7, 11] {
            let mut sim = Sim::new(seed, crate::ISLAND);
            let mut seen = 0;
            let (mut games, mut points, mut cleared, mut wide, mut ended) = (0, 0u32, 0, 0, 0);
            while sim.s.clock.now < 8 * 1440 {
                sim.advance(sim.s.clock.now + 30);
                for e in sim.s.events.iter().filter(|e| e.id > seen) {
                    if e.system != OFFER || e.kind == "closed" {
                        continue;
                    }
                    match e.kind.as_str() {
                        "finished" => games += 1,
                        "cleared the board" => cleared += 1,
                        "missed the board" => wide += 1,
                        "ended" => ended += 1,
                        _ => {}
                    }
                    if seed == 42 {
                        println!(
                            "d{} {:02}:{:02} [{}] {}",
                            e.time / 1440,
                            e.time % 1440 / 60,
                            e.time % 60,
                            e.kind,
                            e.detail
                        );
                        for l in &e.said {
                            println!("      {}: {}", sim.s.data.people[l.who].name, l.text);
                        }
                    }
                }
                seen = sim.s.events.back().map_or(seen, |e| e.id);
            }
            let logs = &sim.s.target_range.logs;
            for log in logs.values() {
                points += u32::from(log.best);
            }
            println!(
                "seed {seed}: {games} rounds, {ended} ended early, {cleared} cleared, {wide} all wide, {} players, mean best {:.1}, skills {:?}",
                logs.len(),
                points as f32 / logs.len().max(1) as f32,
                logs.keys().map(|&i| sim.range_skill(i)).collect::<Vec<_>>()
            );
            assert!(sim.audit().is_empty());
        }
    }
}
