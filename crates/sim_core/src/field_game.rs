//! Pickup football at the Reach's Hill path.
use super::*;

pub const VENUE: &str = "reach-hill-path";
pub const OFFER: &str = "field football";
pub const SIDES: [&str; 2] = ["Gold", "Blue"];
const WAIT: u64 = 42;
const BEAT: u64 = 4;
const RESET: u64 = 3;
const SHOW: u64 = 12;
const POSSESSIONS: u8 = 4;
const MATCH: u64 = (2 * BEAT + RESET) * POSSESSIONS as u64 - RESET;
// Reserve through the result display, even for the earliest arrival.
const SESSION: u64 = WAIT + MATCH + RESET + SHOW + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldPhase {
    Gathering,
    Practice,
    Pass,
    Shot { goal: bool },
    Restart { goal: bool },
    Finished { goal: bool },
    RainedOff,
    Interrupted,
}

impl FieldPhase {
    pub fn live(self) -> bool {
        matches!(
            self,
            Self::Gathering
                | Self::Practice
                | Self::Pass
                | Self::Shot { .. }
                | Self::Restart { .. }
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldGame {
    pub room: Id,
    /// Arrival order. Slots 0 and 2 are Gold, slots 1 and 3 are Blue.
    pub players: [Option<Id>; 4],
    pub started: [u64; 4],
    pub phase: FieldPhase,
    pub phase_start: u64,
    pub deadline: u64,
    pub possession: u8,
    pub score: [u8; 2],
    event: u64,
}

impl FieldGame {
    pub fn attack(self) -> usize {
        usize::from(self.possession % 2)
    }

    /// All four players share one clock, excluding the wait and final reactions.
    pub fn match_clock(self) -> Option<std::ops::Range<u64>> {
        let kickoff = self.started[3];
        matches!(self.phase, FieldPhase::Pass | FieldPhase::Shot { .. } | FieldPhase::Restart { .. })
            .then(|| kickoff..kickoff + MATCH)
    }

    pub fn winner(self) -> Option<usize> {
        (matches!(self.phase, FieldPhase::Finished { .. }) && self.score[0] != self.score[1])
            .then_some(usize::from(self.score[1] > self.score[0]))
    }

    fn set_phase(&mut self, now: u64, phase: FieldPhase, minutes: u64) {
        self.phase = phase;
        self.phase_start = now;
        self.deadline = now + minutes;
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct FieldGames {
    pub game: Option<FieldGame>,
    // One gathering per day, even if the players only manage practice.
    fixture_day: Option<u64>,
    // A win encourages a return. A loss makes the next fixture less inviting.
    form: BTreeMap<Id, (u64, i32)>,
}

pub(super) fn venue(data: &Content) -> Option<Id> {
    data.rooms
        .iter()
        .position(|r| r.key == VENUE && r.outdoor && !r.private && r.rule() == Entry::Public)
}

impl FieldGames {
    pub(super) fn validate(
        &self,
        data: &Content,
        agents: &[Agent],
        now: u64,
    ) -> Result<(), String> {
        let Some(g) = self.game else { return Ok(()) };
        let invalid = || "invalid Hill path fixture in save".to_owned();
        if Some(g.room) != venue(data)
            || g.deadline <= now
            || g.phase_start > now
            || g.possession >= POSSESSIONS
            || g.players[0].is_none()
            || g.score.iter().any(|&n| n > POSSESSIONS / 2)
            || matches!(
                g.phase,
                FieldPhase::Pass
                    | FieldPhase::Shot { .. }
                    | FieldPhase::Restart { .. }
                    | FieldPhase::Finished { .. }
            ) && g.players.contains(&None)
        {
            return Err(invalid());
        }
        for (slot, player) in g.players.into_iter().enumerate() {
            let Some(i) = player else { continue };
            let a = agents.get(i).ok_or_else(invalid)?;
            if g.players[..slot].contains(&None)
                || g.players[..slot].contains(&Some(i))
                || g.phase.live()
                    && (a.room != g.room
                        || a.act != Personal
                        || a.start != g.started[slot]
                        || a.end < g.deadline)
            {
                return Err(invalid());
            }
        }
        Ok(())
    }
}

impl Sim {
    pub fn field_game(&self) -> Option<FieldGame> {
        self.s.field_games.game
    }

    pub(super) fn field_deadline(&self) -> u64 {
        let Some(game) = self.field_game() else {
            return u64::MAX;
        };
        if !game.phase.live() {
            return game.deadline;
        }
        let now = self.s.clock.now;
        let wind = (now / 180 + 1) * 180;
        let rain = (now / 240 + 1) * 240;
        let storm = storms::spell_ahead(self.s.seed, now, game.deadline - now)
            .map_or(u64::MAX, |spell| spell.starts);
        game.deadline.min(wind).min(rain).min(storm)
    }

    pub(super) fn on_field(&self, i: Id) -> bool {
        self.field_game()
            .is_some_and(|g| g.phase.live() && g.players.contains(&Some(i)))
    }

    fn field_closed_at(&self, now: u64) -> bool {
        let weather = self.weather_at(now);
        weather.precip || weather.wind_kmh >= 45
    }

    pub(super) fn field_plan(plan: &Plan) -> bool {
        plan.act == Personal && plan.why.as_ref().is_some_and(|why| why.provider == OFFER)
    }

    pub(super) fn field_offer(&self, i: Id) -> Option<(Id, i32, i32, u64)> {
        let room = self.field_venue?;
        let now = self.s.clock.now;
        let (day, minute) = (now / 1440, now % 1440);
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let game = self.field_game();
        if minute < self.leisure_hour(i)?
            || a.hunger >= 250
            || a.fatigue >= 850
            || a.ill_until > now
            || p.dislikes == "football"
            || self.s.data.district(a.room) != self.s.data.district(room)
            || self.field_closed_at(now)
            || game.map_or(self.s.field_games.fixture_day == Some(day), |g| {
                g.phase != FieldPhase::Gathering || g.players.contains(&Some(i))
            })
        {
            return None;
        }
        let travel = self.walk_estimate(i, a.room, room)?;
        if travel > 24
            || game.map_or(minute + travel + SESSION > 1320, |g| {
                now + travel >= g.deadline
            })
        {
            return None;
        }
        let form = self
            .s
            .field_games
            .form
            .get(&i)
            .filter(|&&(next, _)| day == next)
            .map_or(0, |&(_, lift)| lift);
        Some((
            room,
            p.social / 3 + p.community / 5 + if game.is_some() { 44 } else { 14 },
            form,
            travel,
        ))
    }

    // A trip reserves a slot, but only arrival fills it.
    pub(super) fn take_field_plan(&mut self, i: Id, plan: &Plan) -> bool {
        let now = self.s.clock.now;
        let Some(room) = self.field_venue.filter(|&room| room == plan.to) else {
            self.start(i, Rest, self.get(i).room, 8);
            return true;
        };
        let here = self.get(i).room;
        if self.field_offer(i).is_none() {
            if here == room
                && self.field_game().is_none()
                && self.field_closed_at(now)
                && self.s.field_games.fixture_day != Some(now / 1440)
            {
                self.open_field(i, plan, room);
                let game = self.field_game().unwrap();
                self.close_field(game, FieldPhase::RainedOff);
            } else {
                self.start(i, Rest, here, 8);
            }
            return true;
        }
        if here != room {
            let arrived = self
                .field_game()
                .map_or(0, |g| g.players.iter().flatten().count());
            let inbound = self
                .agents
                .iter()
                .filter(|a| a.act == Travel && a.plan.as_ref().is_some_and(Self::field_plan))
                .count();
            if arrived + inbound < 4 {
                return false;
            }
            self.start(i, Rest, here, 8);
            return true;
        }
        self.football_over_ridge(i);
        if let Some(mut game) = self.field_game() {
            let slot = game.players.iter().position(Option::is_none).unwrap();
            self.start_field_action(i, plan, room);
            game.players[slot] = Some(i);
            game.started[slot] = now;
            if slot == 3 {
                game.set_phase(now, FieldPhase::Pass, BEAT);
                let [a, b, c, d] = game.players.map(|p| &self.s.data.people[p.unwrap()].name);
                let line = format!(
                    "Gold ({a} and {c}) kicks off against Blue ({b} and {d}) at Hill path."
                );
                game.event = self.field_event(i, "kickoff", line, vec![game.event]);
            }
            self.s.field_games.game = Some(game);
        } else {
            self.open_field(i, plan, room);
        }
        true
    }

    fn start_field_action(&mut self, i: Id, plan: &Plan, room: Id) {
        let now = self.s.clock.now;
        self.start(i, Personal, room, SESSION);
        let a = self.edit(i);
        a.session = None;
        a.activity_reason = plan.why.clone().map(|reason| ActivityReason {
            hall_chair: None,
            act: Personal,
            start: now,
            reason,
        });
    }

    fn open_field(&mut self, i: Id, plan: &Plan, room: Id) {
        let now = self.s.clock.now;
        self.start_field_action(i, plan, room);
        let line = format!(
            "{} brings a football to Hill path and waits for three more players.",
            self.s.data.people[i].name
        );
        let event = self.field_event(i, "gathering", line, vec![]);
        self.s.field_games.fixture_day = Some(now / 1440);
        self.s.field_games.game = Some(FieldGame {
            room,
            players: [Some(i), None, None, None],
            started: [now, 0, 0, 0],
            phase: FieldPhase::Gathering,
            phase_start: now,
            deadline: now + WAIT,
            possession: 0,
            score: [0, 0],
            event,
        });
    }

    pub(super) fn leave_field_game(&mut self, i: Id) {
        if self.on_field(i) {
            self.close_field_except(self.field_game().unwrap(), FieldPhase::Interrupted, Some(i));
        }
    }

    pub(super) fn update_field_game(&mut self) {
        let Some(mut game) = self.field_game() else {
            return;
        };
        let now = self.s.clock.now;
        if game.phase.live() && self.field_closed_at(now) {
            self.close_field(game, FieldPhase::RainedOff);
            return;
        }
        if now < game.deadline {
            return;
        }
        match game.phase {
            FieldPhase::Gathering => {
                let line = format!(
                    "Only {} reached Hill path. A few practice touches will do for today.",
                    game.players.iter().flatten().count()
                );
                game.event =
                    self.field_event(game.players[0].unwrap(), "practice", line, vec![game.event]);
                game.set_phase(now, FieldPhase::Practice, 3 * BEAT);
                self.release_field_players(game, None, game.deadline);
            }
            FieldPhase::Pass => {
                let side = game.attack();
                let shooter = game.players[side + 2].unwrap();
                let keeper = game.players[1 - side].unwrap();
                let chance = (60 + (self.get(keeper).fatigue - self.get(shooter).fatigue) / 30)
                    .clamp(25, 85);
                let goal = draw(self.s.seed, shooter, now) % 100 < chance as u64;
                game.set_phase(now, FieldPhase::Shot { goal }, BEAT);
            }
            FieldPhase::Shot { goal } => {
                let side = game.attack();
                let shooter = game.players[side + 2].unwrap();
                let name = &self.s.data.people[shooter].name;
                let team = SIDES[side];
                let (actor, kind, line) = if goal {
                    game.score[side] += 1;
                    let [gold, blue] = game.score;
                    (
                        shooter,
                        "goal",
                        format!("{name} scores for {team}. Gold {gold}–{blue} Blue."),
                    )
                } else {
                    let keeper = game.players[1 - side].unwrap();
                    let keeper_name = &self.s.data.people[keeper].name;
                    (
                        keeper,
                        "save",
                        format!("{keeper_name} saves {name}'s shot for {team}."),
                    )
                };
                game.event = self.field_event(actor, kind, line, vec![game.event]);
                if game.possession + 1 == POSSESSIONS {
                    self.close_field(game, FieldPhase::Finished { goal });
                    return;
                }
                game.set_phase(now, FieldPhase::Restart { goal }, RESET);
            }
            FieldPhase::Restart { .. } => {
                game.possession += 1;
                game.set_phase(now, FieldPhase::Pass, BEAT);
            }
            _ => {
                self.s.field_games.game = None;
                return;
            }
        }
        self.s.field_games.game = Some(game);
    }

    fn close_field(&mut self, game: FieldGame, phase: FieldPhase) {
        self.close_field_except(game, phase, None);
    }

    fn close_field_except(&mut self, mut game: FieldGame, phase: FieldPhase, leaving: Option<Id>) {
        let now = self.s.clock.now;
        game.set_phase(now, phase, SHOW);
        let [gold, blue] = game.score;
        let (kind, line) = match phase {
            FieldPhase::Finished { .. } => match game.winner() {
                Some(winner) => {
                    let [cheers, sighs] = [SIDES[winner], SIDES[1 - winner]];
                    (
                        "won",
                        format!(
                            "{cheers} wins at Hill path. Gold {gold}–{blue} Blue. {cheers} cheers. {sighs} leaves the next fixture to think over."
                        ),
                    )
                }
                None => (
                    "draw",
                    format!("Gold {gold}–{blue} Blue at Hill path. Both sides applaud the draw."),
                ),
            },
            FieldPhase::RainedOff => (
                "canceled",
                "Rain or strong wind closes the Hill path pitch. Fixture called off.".into(),
            ),
            _ => (
                "canceled",
                "A player has to leave Hill path. Fixture called off.".into(),
            ),
        };
        let actor = game.players[game.winner().unwrap_or(0)].unwrap();
        game.event = self.field_event(actor, kind, line, vec![game.event]);
        if matches!(phase, FieldPhase::Finished { .. }) {
            for (slot, i) in game.players.into_iter().enumerate() {
                let i = i.unwrap();
                let (mood, appeal) = match game.winner() {
                    Some(winner) if winner == slot % 2 => (18, 26),
                    Some(_) => (-10, -48),
                    None => (6, 0),
                };
                let a = self.edit(i);
                a.emotion = (a.emotion + mood).clamp(-1000, 1000);
                self.s
                    .field_games
                    .form
                    .insert(i, (now / 1440 + 1, appeal));
            }
        }
        self.release_field_players(game, leaving, game.deadline);
        self.s.field_games.game = Some(game);
    }

    fn release_field_players(&mut self, game: FieldGame, leaving: Option<Id>, until: u64) {
        for (slot, i) in game.players.into_iter().enumerate() {
            let Some(i) = i.filter(|&i| Some(i) != leaving) else {
                continue;
            };
            let a = self.get(i);
            let end = a.end;
            if a.act == Personal
                && a.start == game.started[slot]
                && end > until
                && self.s.clock.queue.remove(&(end, i))
            {
                self.edit(i).end = until;
                self.s.clock.schedule(until, i);
            }
        }
    }

    fn field_event(&mut self, i: Id, kind: &str, detail: String, parents: Vec<u64>) -> u64 {
        self.log(i, OFFER, kind, None, detail, Payload::FieldGame, parents)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pickup_can_resume_the_next_clear_evening() {
        let mut sim = Sim::new(42, VILLAGE);
        let room = sim.field_venue.unwrap();
        let i = (0..sim.s.data.people.len())
            .find(|&i| {
                sim.leisure_hour(i).is_some_and(|hour| hour <= 1140)
                    && sim.s.data.people[i].dislikes != "football"
            })
            .unwrap();
        let a = sim.edit(i);
        a.room = room;
        a.hunger = 0;
        a.fatigue = 0;
        let evening = |day| day * 1440 + 1140;
        let day = (1..30)
            .find(|&d| !sim.field_closed_at(evening(d)) && !sim.field_closed_at(evening(d + 1)))
            .unwrap();
        sim.s.clock.now = evening(day);
        assert!(sim.field_offer(i).is_some());
        sim.s.field_games.fixture_day = Some(day);
        assert!(sim.field_offer(i).is_none());
        sim.s.clock.now = evening(day + 1);
        assert!(sim.field_offer(i).is_some());
    }
}
