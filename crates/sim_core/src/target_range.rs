//! An outdoor score challenge with a sign-up bench and room for a spectator.
use super::*;

pub const VENUE: &str = "reach-target-range";
pub const OFFER: &str = "target range";
const WAIT: u64 = 32;
const TURN: u64 = 7;
const TURNS: usize = 6;
const SHOW: u64 = 12;
const SESSION: u64 = WAIT + TURN * TURNS as u64 + SHOW;
const CLOSE: u64 = 1320;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct RangeVisit {
    pub room: Id,
    pub players: [Option<Id>; 2],
    pub spectator: Option<Id>,
    pub scores: [u8; 2],
    pub turns: usize,
    pub deadline: u64,
    pub result: Option<RangeResult>,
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
            return;
        };
        let now = self.s.clock.now;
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
            let slot = g.turns % 2;
            let player = [host, guest][slot];
            g.scores[slot] += 1 + (draw(self.s.seed, player, now) % 9) as u8;
            g.turns += 1;
            if g.turns < TURNS {
                g.deadline = now + TURN;
                self.s.target_range.visit = Some(g);
                return;
            }
            let [a, b] = g.scores;
            let first = &self.s.data.people[host].name;
            let second = &self.s.data.people[guest].name;
            let reaction = match a.cmp(&b) {
                std::cmp::Ordering::Less => {
                    format!("{second} grins and {first} asks for a rematch")
                }
                std::cmp::Ordering::Greater => {
                    format!("{first} grins and {second} asks for a rematch")
                }
                std::cmp::Ordering::Equal => format!("{first} and {second} laugh at the tie"),
            };
            let witness = g.spectator.map_or_else(String::new, |i| {
                format!(" {} watched from the bench.", self.s.data.people[i].name)
            });
            self.range_event(
                host,
                "finished",
                Some(guest),
                format!(
                    "{first} and {second} finish {a}–{b} at the target range. {reaction}.{witness}"
                ),
                vec![g.event],
            );
            for (i, peer) in [(host, guest), (guest, host)] {
                self.s.target_range.rivalry.insert(i, (peer, now / 1440));
                let a = self.edit(i);
                a.emotion = (a.emotion + 8).min(1000);
            }
            RangeResult::Finished
        } else {
            RangeResult::Alone
        };
        if result != RangeResult::Finished {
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
        }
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
    fn ordinary_range_outing_and_closed_plan() {
        let mut sim = Sim::new(42, ISLAND);
        let finished = (2..=28 * 1440)
            .step_by(2)
            .find_map(|minute| {
                sim.advance(minute);
                sim.range_visit()
                    .filter(|g| g.result == Some(RangeResult::Finished))
            })
            .expect("two residents choose a range visit through the ordinary schedule");
        let [first, second] = finished.players.map(Option::unwrap);
        assert_ne!(first, second);
        assert_eq!(finished.turns, TURNS);
        assert!(
            finished
                .scores
                .into_iter()
                .all(|score| (3..=27).contains(&score))
        );
        assert!(sim.s.events.iter().any(|e| e.system == OFFER
            && e.kind == "finished"
            && e.detail.contains(sim.s.data.people[first].name.as_str())
            && e.detail.contains(sim.s.data.people[second].name.as_str())));
        assert_eq!(sim.s.target_range.rivalry[&second].0, first);

        let night = (sim.s.clock.now / 1440 + 1) * 1440;
        sim.advance(night);
        let here = sim.get(first).room;
        let end = sim.get(first).end;
        sim.s.clock.queue.remove(&(end, first));
        assert!(sim.take_range_plan(
            first,
            &Plan {
                visit: None,
                packed: None,
                act: Personal,
                to: finished.room,
                peer: None,
                score: 0,
                errand: None,
                chore: None,
                why: None,
            }
        ));
        assert_eq!(sim.get(first).act, Rest);
        assert_eq!(sim.get(first).room, here);
    }
}
