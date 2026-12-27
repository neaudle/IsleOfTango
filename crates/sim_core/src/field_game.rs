//! Pickup football at the Reach's Hill path.
//!
//! Whoever turns up kicks a ball about until there are enough for sides.
//! The match is played out by `play`: nothing about it is decided here except
//! who came, how long it lasts and what the island remembers of it.
use super::*;

pub mod customs;
pub mod play;
pub mod tape;
pub use customs::{Called, Change, Custom, Occasion};
use play::{Happening, How, Legs, MINUTE, MOST, P2, Play, Ways};
use std::fmt::Write;

pub const VENUE: &str = "reach-hill-path";
pub const OFFER: &str = "field football";
pub const SIDES: [&str; 2] = ["Gold", "Blue"];
/// How long the first to arrive waits for a game.
const WAIT: u64 = 30;
/// Once there are enough for sides, how much longer they give latecomers.
const SOON: u64 = 8;
const MATCH: u64 = 10;
/// Level at time: next goal wins, for this long.
const EXTRA: u64 = 3;
const SHOW: u64 = 2;
const FEWEST: usize = 4;
// Reserve through the handshakes, even for the earliest arrival.
const SESSION: u64 = WAIT + MATCH + EXTRA + SHOW + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldPhase {
    /// A kick-about while people arrive.
    Gathering,
    Play,
    Finished,
    /// Too few came for sides.
    Practice,
    RainedOff,
    Interrupted,
}

impl FieldPhase {
    pub fn live(self) -> bool {
        matches!(self, Self::Gathering | Self::Play)
    }

    /// Whether the ball is still being stepped.
    pub fn running(self) -> bool {
        matches!(self, Self::Gathering | Self::Play | Self::Finished | Self::Practice)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldGame {
    pub room: Id,
    /// By slot, which is also the player's index in `play.men`.
    pub players: [Option<Id>; MOST],
    pub started: [u64; MOST],
    /// Waiting at halfway for a partner or a vacancy. Never a scorer.
    #[serde(default)]
    pub waiting: Option<(Id, u64)>,
    #[serde(default)]
    pub after_school: bool,
    /// Caregiver, pupil and start of the visit. Independent of the team slots.
    #[serde(default)]
    pub touchline: [Option<(Id, Id, u64)>; MOST],
    pub phase: FieldPhase,
    pub phase_start: u64,
    pub deadline: u64,
    /// The minute of the ball's tick zero.
    pub opened: u64,
    /// Level when time ran out: the next goal wins.
    pub extra: bool,
    pub play: Play,
    knocks: u8,
    /// Trips, tails and dummies told so far this match.
    #[serde(default)]
    scenes: [u8; 3],
    event: u64,
    /// Who last put it in their own net, and who scored last.
    #[serde(default)]
    own: Option<u8>,
    #[serde(default)]
    last_scorer: Option<u8>,
    /// What somebody called for after the whistle (`customs.rs`).
    #[serde(default)]
    pub called: Option<Called>,
}

impl FieldGame {
    pub fn score(&self) -> [u8; 2] {
        self.play.score
    }

    pub fn side(&self, slot: usize) -> usize {
        usize::from(self.play.men[slot].side)
    }

    pub fn count(&self) -> usize {
        self.players.iter().flatten().count()
    }

    /// Everyone on the pitch shares one clock, from kickoff to the whistle.
    pub fn match_clock(&self) -> Option<std::ops::Range<u64>> {
        (self.phase == FieldPhase::Play).then(|| self.phase_start..self.deadline)
    }

    pub fn winner(&self) -> Option<usize> {
        let [gold, blue] = self.play.score;
        (self.phase == FieldPhase::Finished && gold != blue).then_some(usize::from(blue > gold))
    }

    fn set_phase(&mut self, now: u64, phase: FieldPhase, minutes: u64) {
        self.phase = phase;
        self.phase_start = now;
        self.deadline = now + minutes;
    }

    fn attending(&self, i: Id) -> bool {
        self.touchline.iter().flatten().any(|&(who, _, _)| who == i)
            || self.players.contains(&Some(i)) || self.waiting.is_some_and(|(who, _)| who == i)
    }

    fn slot(&self, i: Id) -> Option<usize> {
        self.players.iter().position(|&p| p == Some(i))
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct FieldGames {
    pub game: Option<FieldGame>,
    // A school kick-about leaves the field free for the usual pickup later.
    #[serde(default)]
    school_day: Option<u64>,
    fixture_day: Option<u64>,
    #[serde(default)]
    recording: tape::Tape,
    #[serde(default, with = "tape")]
    last_match: Option<std::sync::Arc<tape::Tape>>,
    // A win encourages a return. A loss makes the next fixture less inviting.
    form: BTreeMap<Id, (u64, i32)>,
    /// What Hill path has come to do after a match.
    #[serde(default)]
    customs: Vec<Custom>,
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
            || g.opened > now
            || g.count() == 0
        {
            return Err(invalid());
        }
        if let Some((i, start)) = g.waiting {
            let a = agents.get(i).ok_or_else(invalid)?;
            if g.phase != FieldPhase::Play || g.count() >= MOST || g.players.contains(&Some(i))
                || a.room != g.room || a.act != Personal || a.start != start || a.end < g.deadline
            {
                return Err(invalid());
            }
        }
        for (slot, visit) in g.touchline.iter().enumerate() {
            let Some(&(who, child, start)) = visit.as_ref() else { continue };
            let a = agents.get(who).ok_or_else(invalid)?;
            if !g.after_school || child >= agents.len() || g.players.contains(&Some(who))
                || g.touchline[..slot].iter().flatten().any(|v| v.0 == who)
                || g.phase.live() && (a.room != g.room || a.act != Personal
                    || a.start != start || a.end < g.deadline)
            {
                return Err(invalid());
            }
        }
        for (slot, player) in g.players.into_iter().enumerate() {
            let Some(i) = player else { continue };
            let a = agents.get(i).ok_or_else(invalid)?;
            if g.players[..slot].contains(&Some(i))
                || !g.play.men[slot].on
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
        // The ball is stepped a minute at a time while anyone is out there.
        if game.phase.running() {
            self.s.clock.now + 1
        } else {
            game.deadline
        }
    }

    pub(super) fn on_field(&self, i: Id) -> bool {
        self.field_game()
            .is_some_and(|g| g.phase.live() && g.attending(i))
    }

    fn field_closed_at(&self, now: u64) -> bool {
        let weather = self.weather_at(now);
        weather.precip || weather.wind_kmh >= 45
    }

    pub(super) fn field_plan(plan: &Plan) -> bool {
        plan.act == Personal && plan.why.as_ref().is_some_and(|why| why.provider == OFFER)
    }

    fn school_pitch(&self, minute: u64) -> bool {
        !self.free_day() && (school::HOME_TIME..16 * 60).contains(&minute)
    }

    fn pitch_used(&self, school: bool, day: u64) -> bool {
        let games = &self.s.field_games;
        let last = if school { games.school_day } else { games.fixture_day };
        last == Some(day)
    }

    pub(super) fn watch_pupil(&self, i: Id) -> Option<(Id, Id, u64)> {
        let game = self.s.field_games.game.as_ref()?;
        let now = self.s.clock.now;
        let a = self.get(i);
        if !game.after_school || !game.phase.live() || game.attending(i)
            || !game.touchline.contains(&None) || self.on_shift(i)
            || a.hunger >= 300 || a.fatigue >= 850 || a.ill_until > now
            || self.field_closed_at(now)
        {
            return None;
        }
        let child = game.players.iter().flatten().copied().find(|&j| {
            self.s.data.people[j].family.caregivers.contains(&i)
        })?;
        let walk = self.walk_estimate(i, a.room, game.room)?;
        let end = game.deadline + if game.phase == FieldPhase::Gathering { MATCH } else { 0 };
        (now + walk + 2 <= end).then_some((game.room, child, walk))
    }

    pub(super) fn field_offer(&self, i: Id) -> Option<(Id, i32, i32, u64)> {
        let room = self.field_venue?;
        let now = self.s.clock.now;
        let (day, minute) = (now / 1440, now % 1440);
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let game = self.field_game();
        // Meet straight after school and the day shift, before supper.
        // On days off the same field is available in the morning too.
        let (open, shift) = self.workday(i);
        let school = game.map_or_else(|| self.school_pitch(minute), |g| g.after_school);
        let free = if school {
            p.role == school::ROLE && p.is_child()
        } else {
            minute >= (open + shift).max(16 * 60) || self.free_daytime(i, minute)
        };
        if p.machine.is_some()
            || !free
            || a.hunger >= 250
            || a.fatigue >= 850
            || a.ill_until > now
            || p.dislikes == "football"
            || self.s.data.district(a.room) != self.s.data.district(room)
            || self.field_closed_at(now)
            || game.map_or(self.pitch_used(school, day), |g| {
                !g.phase.live() || g.attending(i) || g.count() == MOST
            })
        {
            return None;
        }
        let travel = self.walk_estimate(i, a.room, room)?;
        if travel > 24
            || game.map_or(minute + travel + SESSION > 1320, |g| match g.phase {
                // Worth joining a match under way only with some of it left.
                FieldPhase::Play => now + travel + 3 > g.deadline,
                _ => now + travel >= g.deadline,
            })
        {
            return None;
        }
        // Leave the second game to fresh legs, including unused substitutes.
        let form = match self.s.field_games.form.get(&i) {
            Some(&(next, _)) if next > day => return None,
            Some(&(next, lift)) if next == day => lift,
            _ => 0,
        };
        let turnout = if school { 110 } else if game.is_some() { 78 } else { 14 };
        Some((
            room,
            p.social / 3 + p.community / 5 + turnout,
            form,
            travel,
        ))
    }

    /// What this resident's body and temper bring to a game.
    fn field_legs(&self, i: Id) -> Legs {
        let p = &self.s.data.people[i];
        let seed = self.s.seed;
        let gift = |salt: u64, span: u64| (draw(seed, i, salt) % span) as f32 / 100.;
        let prime = match p.age {
            ..=9 => 3.6,
            10..=15 => 4.7,
            16..=39 => 6.,
            40..=54 => 5.4,
            55..=69 => 4.6,
            _ => 3.8,
        };
        Legs {
            pace: prime - 0.45 + gift(7001, 90),
            skill: (0.35 + gift(7002, 50) + if p.likes == "football" { 0.1 } else { 0. }).min(1.),
            nerve: 0.2 + gift(7003, 70),
            wind: (1. - self.get(i).fatigue as f32 / 1400.).clamp(0.35, 1.),
            left_footed: draw(seed, i, 7004) % 7 == 0,
            ways: self.field_ways(i),
        }
    }

    /// What kind of player this resident is: their weight and tail, and
    /// the temper they bring from the rest of their life.
    pub fn field_ways(&self, i: Id) -> Ways {
        let p = &self.s.data.people[i];
        let seed = self.s.seed;
        let gift = |salt: u64, span: u64| (draw(seed, i, salt) % span) as f32 / 100.;
        let share = |v: i32| (v as f32 / 100.).clamp(0., 1.);
        let (duty, community, social) = (share(p.duty), share(p.community), share(p.social));
        let tail = self.tail_of(i);
        Ways {
            mass: self.heft(i),
            // Carried clear of the turf at a run: less of it trails than hangs.
            tail: tail.map_or(0., |t| (t.reach * 0.75).min(1.6)),
            tail_kg: tail.map_or(0., |t| if t.soft { t.kg * 0.3 } else { t.kg }),
            greed: (0.7 - 0.55 * community + gift(7005, 45)).clamp(0., 1.),
            graft: (0.1 + 0.6 * duty + gift(7006, 45)).clamp(0., 1.),
            guile: (gift(7007, 80) + if p.likes == "football" { 0.1 } else { 0. }).min(1.),
            bite: (0.3 - 0.25 * social + gift(7008, 65)).clamp(0., 1.),
            honest: (0.15 + 0.35 * duty + 0.25 * community + gift(7009, 35)).clamp(0., 1.),
        }
    }

    // A trip reserves a place, but only arrival fills it.
    pub(super) fn take_field_plan(&mut self, i: Id, plan: &Plan) -> bool {
        let now = self.s.clock.now;
        let Some(room) = self.field_venue.filter(|&room| room == plan.to) else {
            self.start(i, Rest, self.get(i).room, 8);
            return true;
        };
        let here = self.get(i).room;
        if let Some(child) = plan.peer {
            if self.watch_pupil(i).is_none_or(|(_, j, _)| j != child) {
                self.start(i, Rest, here, 4);
                return true;
            }
            if here != room {
                return false;
            }
            self.start_field_action(i, plan, room);
            let mut game = self.field_game().unwrap();
            let slot = game.touchline.iter().position(Option::is_none).unwrap();
            game.touchline[slot] = Some((i, child, now));
            let line = format!("{} makes it to Hill path to watch {} play.",
                self.s.data.people[i].name, self.s.data.people[child].name);
            game.event = self.field_event(i, "touchline", line, vec![game.event]);
            self.s.field_games.game = Some(game);
            return true;
        }
        if self.field_offer(i).is_none() {
            if here == room
                && self.field_game().is_none()
                && self.field_closed_at(now)
                && !self.pitch_used(self.school_pitch(now % 1440), now / 1440)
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
            let arrived = self.field_game().map_or(0, |g| g.count() + usize::from(g.waiting.is_some()));
            let inbound = self
                .agents
                .iter()
                .filter(|a| a.act == Travel && a.plan.as_ref().is_some_and(|p| p.peer.is_none() && Self::field_plan(p)))
                .count();
            if arrived + inbound < MOST {
                return false;
            }
            self.start(i, Rest, here, 8);
            return true;
        }
        self.football_over_ridge(i);
        if let Some(mut game) = self.field_game() {
            self.start_field_action(i, plan, room);
            if game.phase == FieldPhase::Play {
                let (gold, blue) = (game.play.count(0), game.play.count(1));
                if gold != blue {
                    self.join_side(&mut game, i, now, u8::from(blue < gold));
                } else if let Some((other, start)) = game.waiting.take() {
                    // First in line gets to help the trailing side.
                    let side = u8::from(game.play.score[1] < game.play.score[0]);
                    self.join_side(&mut game, other, start, side);
                    self.join_side(&mut game, i, now, 1 - side);
                } else {
                    game.waiting = Some((i, now));
                }
            } else {
                let slot = game.players.iter().position(Option::is_none).unwrap();
                game.players[slot] = Some(i);
                game.started[slot] = now;
                game.play.enter(slot, 0, self.field_legs(i));
                if game.count() == MOST {
                    game = self.kick_off(game);
                } else if game.count() >= 8 {
                    game.deadline = game.deadline.min(now + SOON);
                }
            }
            self.s.field_games.game = Some(game);
        } else {
            self.open_field(i, plan, room);
        }
        true
    }

    fn join_side(&mut self, game: &mut FieldGame, i: Id, start: u64, side: u8) {
        let slot = game.players.iter().position(Option::is_none).unwrap();
        game.players[slot] = Some(i);
        game.started[slot] = start;
        game.play.enter(slot, side, self.field_legs(i));
        let line = format!("{} comes on for {} at Hill path.",
            self.s.data.people[i].name, SIDES[side as usize]);
        game.event = self.field_event(i, "joined", line, vec![game.event]);
    }

    /// Captains alternate picks. Their estimates vary from match to match.
    fn kick_off(&mut self, mut game: FieldGame) -> FieldGame {
        let now = self.s.clock.now;
        let mut order: Vec<usize> = (0..MOST).filter(|&s| game.players[s].is_some()).collect();
        if order.len() % 2 == 1 {
            let last = *order.iter().max_by_key(|&&s| (game.started[s], s)).unwrap();
            game.waiting = Some((game.players[last].take().unwrap(), game.started[last]));
            game.play.leave(last);
            order.retain(|&s| s != last);
        }
        let worth = |s: usize| {
            let m = &game.play.men[s];
            let opinion = draw(self.s.seed, game.players[s].unwrap(), now) % 40;
            m.pace / 6. + m.skill + opinion as f32 / 100.
        };
        order.sort_by(|&a, &b| worth(b).total_cmp(&worth(a)).then(a.cmp(&b)));
        let mut sides = [0u8; MOST];
        for (pick, &slot) in order.iter().enumerate() {
            sides[slot] = [0, 1, 1, 0][pick % 4];
        }
        self.s.field_games.recording = tape::Tape::default();
        game.play.kick_off(sides);
        game.set_phase(now, FieldPhase::Play, MATCH);
        let names = |side: u8| {
            let people = &self.s.data.people;
            let list: Vec<&str> = (0..MOST)
                .filter(|&s| sides[s] == side)
                .filter_map(|s| game.players[s])
                .map(|i| people[i].name.as_str())
                .collect();
            list.join(", ")
        };
        let line = format!(
            "Sides are picked at Hill path. Gold ({}) kicks off against Blue ({}).",
            names(0),
            names(1)
        );
        let actor = game.players.into_iter().flatten().next().unwrap();
        game.event = self.field_event(actor, "kickoff", line, vec![game.event]);
        game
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
            "{} brings a soccer ball to Hill path and kicks it about, hoping for a game.",
            self.s.data.people[i].name
        );
        let event = self.field_event(i, "gathering", line, vec![]);
        let after_school = self.school_pitch(now % 1440);
        if after_school {
            self.s.field_games.school_day = Some(now / 1440);
        } else {
            self.s.field_games.fixture_day = Some(now / 1440);
        }
        let mut play = Play::new(draw(self.s.seed, i, now));
        play.enter(0, 0, self.field_legs(i));
        let mut players = [None; MOST];
        players[0] = Some(i);
        let mut started = [0; MOST];
        started[0] = now;
        self.s.field_games.game = Some(FieldGame {
            room,
            players,
            started,
            waiting: None,
            after_school,
            touchline: [None; MOST],
            phase: FieldPhase::Gathering,
            phase_start: now,
            deadline: now + WAIT,
            opened: now,
            extra: false,
            play,
            knocks: 0,
            scenes: [0; 3],
            event,
            own: None,
            last_scorer: None,
            called: None,
        });
    }

    /// Someone walks off. The game goes on if there are still sides.
    pub(super) fn leave_field_game(&mut self, i: Id) {
        if !self.on_field(i) {
            return;
        }
        let mut game = self.field_game().unwrap();
        if let Some(v) = game.touchline.iter_mut().find(|v| v.is_some_and(|v| v.0 == i)) {
            *v = None;
            self.s.field_games.game = Some(game);
            return;
        }
        let Some(slot) = game.slot(i) else {
            game.waiting = None;
            self.s.field_games.game = Some(game);
            return;
        };
        game.players[slot] = None;
        game.play.leave(slot);
        if let Some((other, start)) = game.waiting.take() {
            let side = game.play.men[slot].side;
            self.join_side(&mut game, other, start, side);
        }
        if game.count() == 0 {
            self.release_field_players(game, self.s.clock.now + 1);
            self.s.field_games.game = None;
        } else if game.phase == FieldPhase::Play
            && (game.play.count(0) < 2 || game.play.count(1) < 2)
        {
            self.close_field(game, FieldPhase::Interrupted);
        } else {
            self.s.field_games.game = Some(game);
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
        if game.phase.running() {
            let due = (now - game.opened) as u32 * MINUTE;
            let mut seen = Vec::new();
            let recording = &mut self.s.field_games.recording;
            if game.phase == FieldPhase::Play && game.play.tick < due {
                recording.minutes.push(game);
            }
            while game.play.tick < due {
                if let Some(h) = game.play.step() {
                    let kept = !matches!(
                        h,
                        Happening::Knock { .. } | Happening::Foul { .. } | Happening::Juke { down: false, .. }
                    );
                    if game.phase == FieldPhase::Play && kept {
                        recording.highlights.push((game.play.tick, h));
                    }
                    seen.push(h);
                }
            }
            // The wind for the minute to come. Set after stepping, so the
            // picture, which runs ahead from this state, steps the same minute.
            // Bearings run clockwise from north and the map's y runs south.
            let from = self.wind_from_deg_at(now).to_radians();
            let speed = self.weather_at(now).wind_kmh as f32 / 3.6;
            game.play.wind = P2::new(-from.sin() as f32, from.cos() as f32) * speed;
            if game.phase == FieldPhase::Play {
                // Several goals can fall in one minute: tell each at its own score.
                let mut score = game.play.score;
                for h in &seen {
                    if let Happening::Goal { side, .. } = h {
                        score[*side as usize] -= 1;
                    }
                }
                for h in seen {
                    self.field_happening(&mut game, h, &mut score);
                }
                if game.extra && game.play.score[0] != game.play.score[1] {
                    self.close_field(game, FieldPhase::Finished);
                    return;
                }
            }
        }
        if now < game.deadline {
            self.s.field_games.game = Some(game);
            return;
        }
        match game.phase {
            FieldPhase::Gathering if game.count() >= FEWEST => {
                game = self.kick_off(game);
            }
            FieldPhase::Gathering => {
                let line = format!(
                    "Only {} reached Hill path. No sides today, just a kick-about.",
                    game.count()
                );
                let actor = game.players.into_iter().flatten().next().unwrap();
                game.event = self.field_event(actor, "practice", line, vec![game.event]);
                game.set_phase(now, FieldPhase::Practice, SHOW);
                self.release_field_players(game, game.deadline);
            }
            FieldPhase::Play if !game.extra && game.play.score[0] == game.play.score[1] => {
                let [gold, blue] = game.play.score;
                game.extra = true;
                game.deadline = now + EXTRA;
                let line =
                    format!("Gold {gold}–{blue} Blue when time is up at Hill path. Next goal wins.");
                let actor = game.players.into_iter().flatten().next().unwrap();
                game.event = self.field_event(actor, "level", line, vec![game.event]);
            }
            FieldPhase::Play => {
                self.close_field(game, FieldPhase::Finished);
                return;
            }
            _ => {
                self.settle_field_rite(&mut game);
                self.s.field_games.game = None;
                return;
            }
        }
        self.s.field_games.game = Some(game);
    }

    fn field_happening(&mut self, game: &mut FieldGame, h: Happening, score: &mut [u8; 2]) {
        let who = |slot: u8| game.players[slot as usize];
        match h {
            Happening::Goal { side, scorer, assist, own } => {
                let Some(i) = who(scorer) else { return };
                let name = self.s.data.people[i].name.clone();
                let team = SIDES[side as usize];
                score[side as usize] += 1;
                let [gold, blue] = *score;
                let score = format!("Gold {gold}–{blue} Blue.");
                let helper = assist.and_then(who);
                let line = if own {
                    format!("{name} turns the ball into their own net. {score}")
                } else if let Some(j) = helper {
                    let from = &self.s.data.people[j].name;
                    format!("{name} scores for {team} from {from}'s pass. {score}")
                } else {
                    format!("{name} scores for {team}. {score}")
                };
                game.event = self.field_event(i, "goal", line, vec![game.event]);
                if own {
                    game.own = Some(scorer);
                } else {
                    game.last_scorer = Some(scorer);
                }
                let a = self.edit(i);
                a.emotion = (a.emotion + if own { -8 } else { 8 }).clamp(-1000, 1000);
                // A goal made together is remembered by both.
                if let Some(j) = helper {
                    for (a, b) in [(i, j), (j, i)] {
                        let bond = self.edit(a).bonds.entry(b).or_default();
                        bond.familiar += 2;
                        bond.trust = (bond.trust + 1).min(40);
                    }
                }
            }
            Happening::Knock { down, by } if game.knocks < 2 => {
                let (Some(i), Some(j)) = (who(down), who(by)) else { return };
                game.knocks += 1;
                let people = &self.s.data.people;
                let line = if game.side(down as usize) == game.side(by as usize) {
                    format!(
                        "{} runs straight into teammate {} at Hill path and goes sprawling.",
                        people[i].name, people[j].name
                    )
                } else {
                    format!(
                        "{} and {} collide at Hill path and {} is sent sprawling.",
                        people[j].name, people[i].name, people[i].name
                    )
                };
                game.event = self.field_event(i, "knock", line, vec![game.event]);
            }
            Happening::Trip { down, over } if game.scenes[0] < 2 => {
                let (Some(i), Some(j)) = (who(down), who(over)) else { return };
                game.scenes[0] += 1;
                let people = &self.s.data.people;
                let line = if i == j {
                    format!(
                        "{} shows the defender one way at Hill path, catches a foot in their own tail and goes down in a heap.",
                        people[i].name
                    )
                } else {
                    format!(
                        "{} goes headlong over {}'s tail at Hill path. Nobody's fault. Play goes on.",
                        people[i].name, people[j].name
                    )
                };
                game.event = self.field_event(i, "trip", line, vec![game.event]);
                if i != j {
                    self.field_bond(i, j, 1, 0, 0);
                    self.field_bond(j, i, 1, 0, 0);
                }
            }
            Happening::Clobber { down, by } if game.scenes[1] < 2 => {
                let (Some(i), Some(j)) = (who(down), who(by)) else { return };
                game.scenes[1] += 1;
                let people = &self.s.data.people;
                let line = format!(
                    "{} turns for the ball at Hill path and the tail takes {}'s legs away. {} never felt it.",
                    people[j].name, people[i].name, people[j].name
                );
                game.event = self.field_event(i, "tail", line, vec![game.event]);
                self.field_bond(i, j, 1, 0, 1);
            }
            Happening::Juke { by, on, down: true } if game.scenes[2] < 2 => {
                let (Some(i), Some(j)) = (who(by), who(on)) else { return };
                game.scenes[2] += 1;
                let people = &self.s.data.people;
                let line = format!(
                    "{} shows {} one way and goes the other. {} sits down on the turf at Hill path.",
                    people[i].name, people[j].name, people[j].name
                );
                game.event = self.field_event(i, "dummy", line, vec![game.event]);
                self.edit(i).emotion = (self.get(i).emotion + 3).clamp(-1000, 1000);
                self.edit(j).emotion = (self.get(j).emotion - 3).clamp(-1000, 1000);
                self.field_bond(j, i, 1, 0, 1);
            }
            Happening::Given { side, by, on, how, owned, third } => {
                let (Some(i), Some(j)) = (who(by), who(on)) else { return };
                let people = &self.s.data.people;
                let (a, b) = (people[i].name.as_str(), people[j].name.as_str());
                let team = SIDES[side as usize];
                let mut line = match how {
                    How::Sweep if owned => format!(
                        "{a} brings a tail round through {b}'s legs at Hill path and holds up a paw for it. Free kick to {team}."
                    ),
                    How::Sweep => format!(
                        "{a} brings a tail round through {b}'s legs at Hill path. Enough of them saw it. Free kick to {team}."
                    ),
                    How::Barge if owned => format!(
                        "{a} goes through {b} instead of the ball at Hill path, and says so. Free kick to {team}."
                    ),
                    How::Barge => format!(
                        "{a} goes through {b} instead of the ball at Hill path and is shouted down. Free kick to {team}."
                    ),
                    How::Dive => format!(
                        "{b} goes down at Hill path with {a} a yard away and gets the free kick. {a} cannot believe it."
                    ),
                };
                if third {
                    line += &format!(" That is three: {a} is sent to keep goal.");
                }
                let (kind, actor) = if how == How::Dive { ("dive", j) } else { ("foul", i) };
                game.event = self.field_event(actor, kind, line, vec![game.event]);
                match how {
                    // Robbed, and knows by whom.
                    How::Dive => self.field_bond(i, j, 1, -4, 4),
                    _ if owned => self.field_bond(j, i, 1, 0, 0),
                    _ => self.field_bond(j, i, 1, -2, 2),
                }
            }
            Happening::PlayOn { by, on, how } => {
                let (Some(i), Some(j)) = (who(by), who(on)) else { return };
                let people = &self.s.data.people;
                let (a, b) = (people[i].name.as_str(), people[j].name.as_str());
                let (kind, line) = match how {
                    How::Sweep => ("unpunished", format!(
                        "{b} is on the turf at Hill path with an arm up after {a}'s tail came round. Nobody gives it. {b} gets up and remembers."
                    )),
                    How::Barge => ("unpunished", format!(
                        "{b} wants a free kick at Hill path for {a}'s shoulder. Nobody gives it. {b} gets up and remembers."
                    )),
                    How::Dive => ("dive", format!(
                        "{b} goes down at Hill path with nobody near and puts an arm up. \u{201c}Get up,\u{201d} says {a}."
                    )),
                };
                game.event = self.field_event(j, kind, line, vec![game.event]);
                if how == How::Dive {
                    self.edit(j).emotion = (self.get(j).emotion - 6).clamp(-1000, 1000);
                    self.field_bond(i, j, 1, -1, 1);
                } else {
                    self.field_bond(j, i, 1, -3, 4);
                }
            }
            _ => {}
        }
    }

    /// What one player now thinks of another for something done on the pitch.
    fn field_bond(&mut self, i: Id, about: Id, familiar: u32, trust: i32, rivalry: i32) {
        let bond = self.edit(i).bonds.entry(about).or_default();
        bond.familiar += familiar;
        bond.trust = (bond.trust + trust).clamp(-40, 40);
        bond.rivalry = (bond.rivalry + rivalry).clamp(0, 40);
    }

    fn close_field(&mut self, mut game: FieldGame, phase: FieldPhase) {
        let now = self.s.clock.now;
        if let Some((i, start)) = game.waiting.take() {
            self.release_field_player(i, start, now + SHOW);
        }
        game.set_phase(now, phase, SHOW);
        game.play.over = true;
        let [gold, blue] = game.play.score;
        let (kind, line) = match phase {
            FieldPhase::Finished => {
                let games = &mut self.s.field_games;
                if !games.recording.minutes.is_empty() {
                    games.recording.score = game.score();
                    games.last_match = Some(std::mem::take(&mut games.recording).into());
                }
                // The afternoon belonged to whoever scored most, or kept most out.
                let star = (0..MOST)
                    .filter(|&s| game.players[s].is_some())
                    .max_by_key(|&s| (game.play.men[s].goals, game.play.men[s].saves, MOST - s))
                    .and_then(|s| {
                        let m = &game.play.men[s];
                        let name = &self.s.data.people[game.players[s]?].name;
                        match (m.goals, m.saves) {
                            (3.., _) => Some(format!(" {name} scored {}.", m.goals)),
                            (2, _) => Some(format!(" {name} scored twice.")),
                            (_, 4..) => Some(format!(" {name} kept out {} shots.", m.saves)),
                            _ => None,
                        }
                    })
                    .unwrap_or_default();
                match game.winner() {
                    Some(winner) => {
                        let how = if game.extra { " on the next goal" } else { "" };
                        (
                            "won",
                            format!(
                                "{} wins{how} at Hill path. Gold {gold}–{blue} Blue.{star}",
                                SIDES[winner]
                            ),
                        )
                    }
                    None => (
                        "draw",
                        format!("Gold {gold}–{blue} Blue at Hill path. Honours even.{star}"),
                    ),
                }
            }
            FieldPhase::RainedOff => (
                "canceled",
                "Rain or strong wind closes the Hill path pitch. Fixture called off.".into(),
            ),
            _ => (
                "canceled",
                "Too many have had to leave Hill path. Fixture called off.".into(),
            ),
        };
        let winner = game.winner();
        let actor = (0..MOST)
            .filter(|&s| winner.is_none_or(|w| game.side(s) == w))
            .find_map(|s| game.players[s])
            .or_else(|| game.players.into_iter().flatten().next())
            .unwrap();
        game.event = self.field_event(actor, kind, line, vec![game.event]);
        if phase == FieldPhase::Finished {
            for slot in 0..MOST {
                let Some(i) = game.players[slot] else { continue };
                let (mood, appeal) = match winner {
                    Some(w) if w == game.side(slot) => (18, 26),
                    Some(_) => (-10, -48),
                    None => (6, 0),
                };
                // Ten minutes of running is felt in the legs afterwards.
                let spent = ((1. - game.play.men[slot].wind) * 160.) as i32;
                let a = self.edit(i);
                a.emotion = (a.emotion + mood).clamp(-1000, 1000);
                a.fatigue = (a.fatigue + 30 + spent).min(1000);
                self.s.field_games.form.insert(i, (now / 1440 + 1, appeal));
            }
            for (who, child, since) in game.touchline.into_iter().flatten() {
                if since < now && game.players.contains(&Some(child)) {
                    self.field_bond(child, who, 2, 1, 0);
                    self.field_bond(who, child, 2, 0, 0);
                    let a = self.edit(child);
                    a.emotion = (a.emotion + 6).min(1000);
                }
            }
            self.call_field_rite(&mut game);
        }
        self.release_field_players(game, game.deadline);
        self.s.field_games.game = Some(game);
    }

    fn release_field_players(&mut self, game: FieldGame, until: u64) {
        for (who, _, start) in game.touchline.into_iter().flatten() {
            self.release_field_player(who, start, until);
        }
        for (slot, i) in game.players.into_iter().enumerate() {
            let Some(i) = i else { continue };
            self.release_field_player(i, game.started[slot], until);
        }
    }

    fn release_field_player(&mut self, i: Id, start: u64, until: u64) {
        let a = self.get(i);
        let end = a.end;
        if a.act == Personal && a.start == start && end > until && self.s.clock.queue.remove(&(end, i)) {
            self.edit(i).end = until;
            self.s.clock.schedule(until, i);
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

    #[test]
    fn school_sides_and_their_families_share_the_pitch_before_pickup() {
        let mut sim = Sim::new(42, EVERYONE);
        let mut played = Vec::new();
        let mut watched = false;
        for minute in school::HOME_TIME..=1440 * 24 {
            sim.advance(minute);
            let Some(g) = sim.field_game() else { continue };
            if g.phase != FieldPhase::Play {
                continue;
            }
            let day = minute / 1440;
            if !g.after_school {
                assert!(g.players.iter().flatten().all(|&i| !played.contains(&(day, i))));
                if watched && played.iter().any(|&(d, _)| d == day) {
                    return;
                }
                continue;
            }
            assert!(minute % 1440 >= school::HOME_TIME);
            assert!(g.players.iter().flatten().all(|&i| sim.is_child(i)));
            if g.phase_start == minute && !g.extra {
                assert_eq!(g.play.count(0), g.play.count(1));
                played.extend(g.players.iter().flatten().map(|&i| (day, i)));
            }
            for &(adult, child, _) in g.touchline.iter().flatten() {
                assert!(sim.s.data.people[child].family.caregivers.contains(&adult));
                assert_eq!(sim.get(adult).room, g.room);
                assert!(!g.players.contains(&Some(adult)));
                watched = true;
            }
            sim.s.field_games.validate(&sim.s.data, &sim.agents, minute).unwrap();
        }
        // A pickup game on the same evening ends the watch early; without
        // one, the school sides must still have played with family looking on.
        assert!(watched && !played.is_empty(), "no school game with family watching, watched={watched}");
    }

    #[test]
    fn free_morning_pairs_latecomers_and_fills_a_vacancy() {
        let mut sim = Sim::new(5, VILLAGE);
        let room = sim.field_venue.unwrap();
        let now = (0..12)
            .map(|week| (week * 7 + 5) * 1440 + 630)
            .find(|&t| !sim.field_closed_at(t))
            .unwrap();
        sim.s.clock.now = now;
        let players: Vec<_> = sim.s.data.active_residents()
            .filter(|p| p.machine.is_none() && p.dislikes != "football")
            .map(|p| p.id).take(7).collect();
        let plan = Plan {
            act: Personal, to: room, score: 0, peer: None, packed: None,
            visit: None, chore: None, errand: None, why: None,
        };
        let arrive = |sim: &mut Sim, i| {
            let a = sim.edit(i);
            a.room = room;
            a.fatigue = 0;
            a.hunger = 0;
            assert!(sim.field_offer(i).is_some());
            assert!(sim.take_field_plan(i, &plan));
        };
        for &i in &players[..5] {
            arrive(&mut sim, i);
        }
        let game = sim.kick_off(sim.field_game().unwrap());
        assert_eq!(game.waiting, Some((players[4], now)));
        assert_eq!([game.play.count(0), game.play.count(1)], [2, 2]);
        sim.s.field_games.game = Some(game);
        assert!(sim.field_offer(players[4]).is_none());
        arrive(&mut sim, players[5]);
        let game = sim.field_game().unwrap();
        assert_eq!([game.play.count(0), game.play.count(1)], [3, 3]);
        assert!(game.waiting.is_none());
        arrive(&mut sim, players[6]);
        sim.leave_field_game(players[0]);
        let game = sim.field_game().unwrap();
        assert_eq!([game.play.count(0), game.play.count(1)], [3, 3]);
        assert_eq!(game.players[0], Some(players[6]));
        assert!(game.waiting.is_none());
    }

    /// What two weeks at Hill path look like:
    /// cargo test -p sim_core --lib a_month_of_fixtures -- --ignored --nocapture
    #[test]
    #[ignore]
    fn a_month_of_fixtures() {
        for (name, content) in [("village", VILLAGE), ("island", crate::EVERYONE)] {
            // The roster the game is played with, so these minutes are the
            // ones a capture or a player will find.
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
                    if kind != "goal" {
                        println!("{name} day {} {:02}:{:02} {kind}: {detail}", t / 1440, t % 1440 / 60, t % 60);
                    }
                }
            }
        }
    }

    /// When and where bodies meet at Hill path, to aim a capture at
    /// (`rehearse.txt`: `pitch=SECONDS` past the printed minute):
    /// cargo test -p sim_core --lib field_game::tests::where_to_look -- --ignored --nocapture
    #[test]
    #[ignore]
    fn where_to_look() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        let r = &sim.s.data.rooms[sim.field_venue.unwrap()];
        println!("pitch centre x {} z {}", r.x + 33., r.y + 16.);
        for minute in 1..=12 * 1440 {
            sim.advance(minute);
            let Some(game) = sim.field_game().filter(|g| g.phase == FieldPhase::Play) else { continue };
            let mut ahead = game.play;
            let name = |slot: u8| {
                let m = &game.play.men[slot as usize];
                let p = &sim.s.data.people[game.players[slot as usize].unwrap()];
                format!("{} ({} {:.0}kg tail {:.1} {:?})", p.name, p.age, m.ways.mass, m.ways.tail, m.ways.habit())
            };
            for tick in 0..MINUTE {
                let Some(h) = ahead.step() else { continue };
                let (a, b) = match h {
                    Happening::Trip { down, over } => (down, over),
                    Happening::Clobber { down, by } => (down, by),
                    Happening::Juke { by, on, down: true } => (on, by),
                    Happening::Foul { by, on, .. } => (on, by),
                    Happening::Given { by, on, .. } | Happening::PlayOn { by, on, .. } => (on, by),
                    _ => continue,
                };
                let at = ahead.men[a as usize].at;
                println!(
                    "minute {minute} (day {} {:02}:{:02}) +{:.1}s {h:?} at ({:.0}, {:.0}): {} / {}",
                    minute / 1440, minute % 1440 / 60, minute % 60,
                    tick as f32 / play::TICKS as f32, at.x, at.z, name(a), name(b)
                );
            }
        }
    }

    #[test]
    fn the_island_tells_what_bodies_did_to_each_other_and_who_holds_it_against_whom() {
        let mut sim = Sim::new(5, VILLAGE);
        let mut kinds = std::collections::BTreeMap::new();
        let mut seen = 0;
        for minute in 1..=14 * 1440 {
            sim.advance(minute);
            let from = seen;
            for e in sim.s.events.iter().filter(|e| e.id >= from && e.system == OFFER) {
                seen = e.id + 1;
                *kinds.entry(e.kind.clone()).or_insert(0) += 1;
            }
        }
        let count = |names: &[&str]| names.iter().map(|k| kinds.get(*k).copied().unwrap_or(0)).sum::<u32>();
        assert!(count(&["trip", "tail"]) >= 2, "{kinds:?}");
        assert!(count(&["dummy"]) >= 2, "{kinds:?}");
        assert!(count(&["foul", "unpunished", "dive"]) >= 1, "{kinds:?}");
        // Told sparingly: a match is not a list of falls.
        let matches = count(&["won", "draw"]).max(1);
        assert!(count(&["trip", "tail", "dummy"]) <= matches * 6, "{kinds:?}");
        // Something done on the pitch is carried off it.
        let grudges = sim.agents.iter().flat_map(|a| a.bonds.values()).filter(|b| b.rivalry > 0).count();
        assert!(grudges > 0, "nobody holds anything against anybody");
    }

    #[test]
    fn a_match_is_played_to_a_result_the_island_records() {
        // Find an evening on which sides are picked, whatever day that is.
        let mut sim = Sim::new(5, VILLAGE);
        let mut kicked_off = None;
        let mut most = 0;
        for minute in 1..=10 * 1440 {
            sim.advance(minute);
            let Some(game) = sim.field_game() else {
                if kicked_off.is_some() {
                    break;
                }
                continue;
            };
            assert_eq!(game.play.tick, (minute - game.opened) as u32 * MINUTE);
            if game.phase == FieldPhase::Play {
                kicked_off.get_or_insert(minute);
                most = most.max(game.count());
                assert!(game.play.count(0) >= 2 && game.play.count(1) >= 2);
                assert!(game.play.count(0).abs_diff(game.play.count(1)) <= 1);
            }
            if game.phase == FieldPhase::Finished {
                let goals = sim
                    .s
                    .events
                    .iter()
                    .filter(|e| e.system == OFFER && e.kind == "goal" && e.time >= kicked_off.unwrap())
                    .count();
                let tape = sim.last_match().unwrap();
                assert_eq!(tape.score, game.score());
                let recorded = tape.highlights.iter()
                    .filter(|(_, h)| matches!(h, Happening::Goal { .. }))
                    .count();
                assert_eq!(recorded, goals);
                for &(tick, event) in &tape.highlights {
                    let mut replay = tape.before(tick).play;
                    while replay.tick + 1 < tick {
                        replay.step();
                    }
                    assert_eq!(replay.step(), Some(event));
                }
                assert_eq!(goals, usize::from(game.play.score[0] + game.play.score[1]));
                assert!(most >= FEWEST);
                return;
            }
        }
        panic!("no match was finished in ten days (kickoff: {kicked_off:?})");
    }
}
