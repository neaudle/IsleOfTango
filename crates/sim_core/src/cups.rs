//! Dice cups at the Beer Hall: a bluffing game for two to four.
//!
//! Everyone at the table has three dice under a cup and sees only their own.
//! In turn each either raises the bid ("three fours": there are at least
//! three fours under all the cups together) or calls the last bidder a
//! liar. Then every cup is lifted. If the bid was there, the caller loses a
//! die; if not, the bidder does. Whoever lost starts the next round, and the
//! last one holding a die wins.
//!
//! A resident bids by the odds as they see them from their own cup, with a
//! nerve of their own: the bold push a bid they cannot see, the careful
//! call sooner. Someone who has sat with the bidder before sometimes reads
//! whether they hold the face at all, and someone caught lying often enough
//! is believed less by the whole table.
//!
//! The observer may take one player's cup ([`Sim::take_cup`]). When that
//! player's turn comes the table waits a few minutes for
//! [`Sim::cups_play`]; left unanswered, the resident plays for themselves.
use super::*;
use crate::dialogue::Line;

pub const VENUE: &str = "reach-beer-hall";
pub const OFFER: &str = "dice cups";
/// Dice under each cup when the game starts.
pub const DICE: u8 = 3;
/// Chairs at the table.
pub const SEATS: usize = 4;
const WAIT: u64 = 22;
/// After a second player sits, how long the table waits for more.
const GATHER: u64 = 5;
const TURN: u64 = 1;
/// The pause with the cups lifted before the next round is rolled.
const REVEAL: u64 = 2;
/// The longest a game runs before the table calls it a night.
const PLAY: u64 = 60;
const SHOW: u64 = 8;
const SESSION: u64 = WAIT + GATHER + PLAY + SHOW;
const OPEN: u64 = 17 * 60;
const CLOSE: u64 = 22 * 60 + 10;
/// Minutes a turn waits for the observer's hand before the resident plays.
const PATIENCE: u8 = 4;
/// Games set out in one evening.
const GAMES: u8 = 2;

/// "At least `count` dice show `face`", and whose bid it is (a seat).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bid {
    pub count: u8,
    pub face: u8,
    pub by: usize,
    /// The bidder had none of the face under their own cup.
    bare: bool,
}

impl Bid {
    /// A bid as it is heard across the table.
    pub fn new(count: u8, face: u8, by: usize) -> Self {
        Bid { count, face, by, bare: false }
    }
}

/// What a player does on their turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Move {
    Bid(u8, u8),
    Call,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    pub who: Id,
    /// What is under the cup this round. Empty once they are out.
    pub dice: Vec<u8>,
    started: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// One player with the cups out, hoping for company.
    Waiting,
    /// Two or more seated, a few minutes for anyone else.
    Gathering,
    Bidding,
    Over,
}

/// The cups as they were lifted at the last call.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reveal {
    pub bid: Bid,
    /// The seat that called.
    pub caller: usize,
    /// How many of the face there really were.
    pub there: u8,
    /// The seat that lost a die.
    pub loser: usize,
    /// Every cup, by seat.
    pub dice: Vec<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CupsGame {
    pub room: Id,
    pub seats: Vec<Seat>,
    pub phase: Phase,
    pub round: u32,
    /// The seat whose turn it is.
    pub turn: usize,
    /// This round's bids, oldest first.
    pub bids: Vec<Bid>,
    pub shown: Option<Reveal>,
    pub winner: Option<Id>,
    pub deadline: u64,
    /// The turn that is due waits for the observer's hand.
    #[serde(default)]
    pub waiting: bool,
    #[serde(default)]
    waited: u8,
    /// When the first round was rolled.
    began: u64,
    /// The first to lose their last die.
    first_out: Option<Id>,
    event: u64,
}

impl CupsGame {
    pub fn live(&self) -> bool {
        self.phase != Phase::Over
    }

    pub fn bid(&self) -> Option<Bid> {
        self.bids.last().copied()
    }

    /// Dice still under cups, all told.
    pub fn total(&self) -> u8 {
        self.seats.iter().map(|s| s.dice.len() as u8).sum()
    }

    pub fn seat_of(&self, i: Id) -> Option<usize> {
        self.seats.iter().position(|s| s.who == i)
    }

    fn alive(&self) -> usize {
        self.seats.iter().filter(|s| !s.dice.is_empty()).count()
    }

    fn next_alive(&self, from: usize) -> usize {
        let n = self.seats.len();
        (1..=n)
            .map(|k| (from + k) % n)
            .find(|&k| !self.seats[k].dice.is_empty())
            .unwrap_or(from)
    }
}

/// One resident's life at the cups.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CupsLog {
    pub games: u32,
    pub wins: u32,
    /// Times their bid was called.
    pub called: u32,
    /// Times a called bid of theirs was not there.
    pub caught: u32,
    /// Times they called and were right.
    pub good_calls: u32,
    pub bad_calls: u32,
}

impl CupsLog {
    /// The table has seen enough to doubt this one's bids.
    pub fn known_bluffer(&self) -> bool {
        self.called >= 4 && self.caught * 2 > self.called
    }
}

/// What a player makes of the bid in front of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Read {
    pub bidder: Id,
    /// The chance the bid is there, by the dice they can see alone.
    pub odds: f32,
    /// They caught something in the bidder's manner: `true` if the bidder
    /// seems to hold none of the face.
    pub tell: Option<bool>,
    /// The bidder has been caught often enough to be doubted.
    pub doubted: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Cups {
    pub game: Option<CupsGame>,
    visits: BTreeMap<Id, u64>,
    /// The day of the latest game set out, and how many that day.
    #[serde(default)]
    evening: (u64, u8),
    logs: BTreeMap<Id, CupsLog>,
}

impl Cups {
    pub(super) fn validate(&self, data: &Content, agents: &[Agent], now: u64) -> Result<(), String> {
        let Some(g) = &self.game else { return Ok(()) };
        let total = g.total();
        if g.deadline <= now
            || g.seats.is_empty()
            || g.seats.len() > SEATS
            || g.turn >= g.seats.len()
            || !data.rooms.get(g.room).is_some_and(|r| r.key == VENUE)
            || g.seats.iter().any(|s| {
                s.who >= agents.len()
                    || s.dice.len() > DICE as usize
                    || s.dice.iter().any(|d| !(1..=6).contains(d))
            })
            || (1..g.seats.len()).any(|k| g.seats[..k].iter().any(|s| s.who == g.seats[k].who))
            || g.bids
                .iter()
                .any(|b| b.by >= g.seats.len() || b.count == 0 || b.count > total.max(1) || !(1..=6).contains(&b.face))
            || (g.phase == Phase::Bidding && (g.alive() < 2 || g.seats[g.turn].dice.is_empty()))
        {
            return Err("invalid dice cups game in save".into());
        }
        Ok(())
    }
}

/// How many of these dice show the face.
pub fn holds(dice: &[u8], face: u8) -> u8 {
    dice.iter().filter(|&&d| d == face).count() as u8
}

/// The chance that at least `need` of `unknown` fair dice show one face.
pub fn at_least(unknown: u32, need: i32) -> f64 {
    if need <= 0 {
        return 1.;
    }
    let need = need as u32;
    if need > unknown {
        return 0.;
    }
    let p: f64 = 1. / 6.;
    let mut sum = 0.;
    let mut choose = 1.;
    for k in 0..=unknown {
        if k > 0 {
            choose *= f64::from(unknown - k + 1) / f64::from(k);
        }
        if k >= need {
            sum += choose * p.powi(k as i32) * (1. - p).powi((unknown - k) as i32);
        }
    }
    sum
}

/// Whether this bid may follow the last: more dice, or as many of a higher
/// face, and never more than are on the table.
pub fn legal(prev: Option<Bid>, count: u8, face: u8, total: u8) -> bool {
    count >= 1
        && count <= total
        && (1..=6).contains(&face)
        && prev.is_none_or(|b| count > b.count || (count == b.count && face > b.face))
}

const NUMBER: [&str; 13] = [
    "no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
    "twelve",
];
const FACE: [&str; 7] = ["", "one", "two", "three", "four", "five", "six"];

/// "three fours", "one six".
pub fn bid_words(count: u8, face: u8) -> String {
    let face_word = FACE[usize::from(face.min(6))];
    let plural = match (count, face) {
        (1, _) => face_word.to_string(),
        (_, 6) => "sixes".to_string(),
        _ => format!("{face_word}s"),
    };
    format!("{} {plural}", NUMBER[usize::from(count.min(12))])
}

/// What gives a body away when it bids a face it does not hold.
pub fn tell_words(body: &str) -> &'static str {
    match body {
        "engineered-otter" | "engineered-seal" => "whiskers are twitching",
        "engineered-wolf" | "engineered-bear" => "ears have gone flat",
        "engineered-fox" => "tail will not keep still",
        "engineered-lynx" => "ear tufts keep flicking",
        "engineered-dragon" => "tail tip is tapping the floor",
        _ => "fingers are drumming on the cup",
    }
}

/// How bold a bidder is, in a few words.
pub fn nerve_words(nerve: u32) -> &'static str {
    match nerve {
        0..=34 => "a careful bidder who calls early",
        35..=49 => "a steady bidder",
        50..=64 => "a bold bidder",
        _ => "a shameless bidder who would rather raise than call",
    }
}

/// What a resident does with these dice, by the odds and their nerve.
/// `prev` is the bid to answer and how many dice its bidder holds.
fn choose(
    mine: &[u8],
    total: u8,
    prev: Option<(Bid, u8)>,
    nerve: u32,
    tell: Option<bool>,
    doubted: bool,
    roll: u64,
) -> Move {
    let unknown = u32::from(total) - mine.len() as u32;
    let there = |count: u8, face: u8| at_least(unknown, i32::from(count) - i32::from(holds(mine, face)));
    let nerve_f = f64::from(nerve.min(100)) / 100.;
    // What they are happy to say without blinking.
    let comfort = 0.5 - 0.25 * nerve_f;
    let bid = prev.map(|p| p.0);
    let low = bid.map_or(1, |b| b.count);
    let high = bid.map_or(total, |b| (b.count + 2).min(total));
    let mut safest: Option<(f64, u8, u8)> = None;
    let mut boldest: Option<(u8, u8, f64)> = None;
    for count in low..=high {
        for face in 1..=6u8 {
            if !legal(bid, count, face, total) {
                continue;
            }
            let jitter = (draw(roll, usize::from(count) * 7 + usize::from(face), 77) % 100) as f64 / 100.;
            let q = there(count, face) + jitter * (0.03 + 0.07 * nerve_f);
            if safest.is_none_or(|s| q > s.0) {
                safest = Some((q, count, face));
            }
            // A bold bid is one they hold a die of, pushed as far as is
            // comfortable.
            if q >= comfort
                && holds(mine, face) > 0
                && boldest.is_none_or(|b| (count, face) > (b.0, b.1))
            {
                boldest = Some((count, face, q));
            }
        }
    }
    let Some((q_safe, c_safe, f_safe)) = safest else {
        return Move::Call;
    };
    let raise = match boldest {
        Some((count, face, q)) if nerve >= 45 || q_safe < comfort => (q, count, face),
        _ => (q_safe, c_safe, f_safe),
    };
    let Some((b, bidder_dice)) = prev else {
        return Move::Bid(raise.1, raise.2);
    };
    let need = i32::from(b.count) - i32::from(holds(mine, b.face));
    let blind = at_least(unknown, need);
    // A bidder who holds one of the face needs one fewer from the rest.
    let honest = at_least(unknown.saturating_sub(1), need - 1);
    let bare = at_least(unknown.saturating_sub(u32::from(bidder_dice)), need);
    let p = match tell {
        Some(true) => bare,
        Some(false) => honest,
        None => {
            let trust = if doubted { 0.35 } else { 0.65 };
            trust * honest + (1. - trust) * blind
        }
    };
    let lean = (nerve_f - 0.5) / 4.;
    if 1. - p > raise.0 + lean {
        Move::Call
    } else {
        Move::Bid(raise.1, raise.2)
    }
}

const CALL: [&str; 6] = [
    "Liar.",
    "No. Lift them.",
    "I don't believe a word of it. Cups up.",
    "You haven't got that. Show me.",
    "That's one too many. Lift.",
    "Not a chance. Let's see them.",
];
const CAUGHT: [&str; 6] = [
    "Worth a try.",
    "You weren't supposed to look at me like that.",
    "I nearly had you.",
    "Fine. Fine! Take it.",
    "It was a good story, though.",
    "I'd have believed me.",
];
const STOOD: [&str; 6] = [
    "Count them. Go on, count them.",
    "I never lie. Not when I don't have to.",
    "That'll cost you a die.",
    "You should trust me more.",
    "There they are. Every one.",
    "And you were so sure.",
];
const WRONG: [&str; 5] = [
    "Well. That's embarrassing.",
    "They were really there. Huh.",
    "I'd have sworn you were lying.",
    "Don't. Don't say anything.",
    "Next time I'll keep my mouth shut.",
];
const WON: [&str; 5] = [
    "Last cup standing. Same again tomorrow?",
    "I'll take that. Who's fetching the glasses?",
    "You all bid like you want to be caught.",
    "That's how it's done. Mostly luck. Don't tell anyone.",
    "I'm keeping these dice. They like me.",
];
const LOST: [&str; 5] = [
    "Tomorrow. Same table. I want my revenge.",
    "I had the dice and no sense.",
    "You've a face like a shut door, you know that?",
    "Well played. I mean it, and I hate it.",
    "The dice were against me from the first roll.",
];

impl Sim {
    pub fn cups_game(&self) -> Option<&CupsGame> {
        self.s.cups.game.as_ref()
    }

    /// Everyone seated while a game is on or gathering. First is whoever is
    /// about to bid.
    pub fn cups_players(&self) -> Vec<Id> {
        let Some(g) = self.cups_game().filter(|g| g.live()) else {
            return vec![];
        };
        let mut v: Vec<Id> = g
            .seats
            .iter()
            .filter(|s| g.phase != Phase::Bidding || !s.dice.is_empty())
            .map(|s| s.who)
            .collect();
        if g.phase == Phase::Bidding {
            let next = g.seats[g.turn].who;
            v.sort_by_key(|&i| i != next);
        }
        v
    }

    /// Seated at a game that is on or gathering, and still in it.
    pub(super) fn at_cups(&self, i: Id) -> bool {
        self.cups_game().is_some_and(|g| {
            g.live()
                && g.seats
                    .iter()
                    .any(|s| s.who == i && (g.phase != Phase::Bidding || !s.dice.is_empty()))
        })
    }

    /// Whose bid or call is next, once the dice are rolled.
    #[cfg(test)]
    fn cups_turn(&self) -> Option<Id> {
        let g = self.cups_game().filter(|g| g.phase == Phase::Bidding)?;
        Some(g.seats[g.turn].who)
    }

    pub fn cups_log(&self, i: Id) -> CupsLog {
        self.s.cups.logs.get(&i).copied().unwrap_or_default()
    }

    /// How readily this resident bids what they cannot see, 20 to 80.
    pub fn cups_nerve(&self, i: Id) -> u32 {
        let born = 20 + (draw(self.s.seed, i, 61_331) % 46) as i32;
        (born + (self.s.data.people[i].social - 50) / 4).clamp(20, 80) as u32
    }

    /// What this player makes of the bid in front of them: the odds from
    /// their own cup, and whatever they caught in the bidder's manner.
    pub fn cups_read(&self, i: Id) -> Option<Read> {
        let g = self.cups_game().filter(|g| g.phase == Phase::Bidding)?;
        let seat = g.seat_of(i)?;
        let b = g.bid()?;
        if b.by == seat || g.seats[seat].dice.is_empty() {
            return None;
        }
        let bidder = g.seats[b.by].who;
        let mine = &g.seats[seat].dice;
        let unknown = u32::from(g.total()) - mine.len() as u32;
        let odds = at_least(unknown, i32::from(b.count) - i32::from(holds(mine, b.face))) as f32;
        // Company teaches a face: every evening spent with the bidder, and
        // every game at the cups, makes a tell easier to catch.
        let familiar = self
            .get(i)
            .bonds
            .get(&bidder)
            .map_or(0, |bond| bond.familiar.min(15) * 2);
        let chance = 15 + u64::from(familiar) + u64::from(self.cups_log(i).games.min(20));
        let salt = u64::from(g.round) * 64 + g.bids.len() as u64;
        let caught = draw(self.s.seed, i, 61_337 + salt + g.began * 131) % 100 < chance;
        Some(Read {
            bidder,
            odds,
            tell: caught.then_some(b.bare),
            doubted: self.cups_log(bidder).known_bluffer(),
        })
    }

    /// Whose cup the observer has taken.
    pub fn cup_hand(&self) -> Option<Id> {
        self.cup_hand
    }

    /// The player whose turn waits on the observer right now.
    pub fn cups_waiting(&self) -> Option<Id> {
        let g = self.cups_game()?;
        (g.waiting && g.phase == Phase::Bidding)
            .then_some(self.cup_hand)
            .flatten()
    }

    /// The observer takes this player's cup for the rest of the game.
    pub fn take_cup(&mut self, i: Id) -> Result<(), String> {
        if !self.cups_players().contains(&i) {
            return Err("They are not at the cups just now.".into());
        }
        self.cup_hand = Some(i);
        Ok(())
    }

    /// The observer steps back: the resident plays for themselves.
    pub fn drop_cup(&mut self) {
        self.cup_hand = None;
        if let Some(g) = &mut self.s.cups.game {
            g.waiting = false;
            g.waited = 0;
        }
    }

    /// The observer's bid or call for the turn that is waiting.
    pub fn cups_play(&mut self, i: Id, mv: Move) -> Result<(), String> {
        let Some(mut g) = self.s.cups.game.clone().filter(|g| g.waiting && g.phase == Phase::Bidding)
        else {
            return Err("It is not their turn.".into());
        };
        if self.cup_hand != Some(i) || g.seats[g.turn].who != i {
            return Err("It is not their turn.".into());
        }
        match mv {
            Move::Call if g.bid().is_none() => {
                return Err("Nobody has bid yet: there is nothing to call.".into());
            }
            Move::Bid(count, face) if !legal(g.bid(), count, face, g.total()) => {
                return Err("That bid does not raise the last one.".into());
            }
            _ => {}
        }
        g.waiting = false;
        g.waited = 0;
        self.cups_move(g, mv);
        Ok(())
    }

    fn cups_line(&self, i: Id, salt: u64, lines: &[&str]) -> String {
        let n = u64::from(self.cups_log(i).called + self.cups_log(i).good_calls + self.cups_log(i).bad_calls);
        lines[((draw(self.s.seed, i, salt) + n) % lines.len() as u64) as usize].to_string()
    }

    pub(super) fn cups_deadline(&self) -> u64 {
        self.cups_game().map_or(u64::MAX, |g| g.deadline)
    }

    pub(super) fn cups_offer(&self, i: Id) -> Option<(Id, i32)> {
        let room = self.cups_venue?;
        let now = self.s.clock.now;
        let minute = now % 1440;
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let hosting = match self.cups_game() {
            None if self.s.cups.evening == (now / 1440, GAMES) => return None,
            None => true,
            Some(g)
                if matches!(g.phase, Phase::Waiting | Phase::Gathering)
                    && g.seats.len() < SEATS
                    && g.seat_of(i).is_none() =>
            {
                false
            }
            _ => return None,
        };
        if self.s.cups.visits.get(&i) == Some(&(now / 1440))
            || p.age < 18
            || self.s.data.district(a.room) != self.s.data.district(room)
            || minute < self.leisure_hour(i)?.max(OPEN)
            || minute + if hosting { SESSION } else { SESSION - WAIT } > CLOSE
            || a.hunger >= 200
            || a.fatigue >= 800
            || a.ill_until > now
            || p.dislikes == OFFER
            || (hosting && p.social < 40)
        {
            return None;
        }
        let keen = (self.cups_log(i).wins * 3).min(12) as i32;
        let near = if a.room == room { 14 } else { 0 };
        Some((room, p.social / 4 + keen + near + if hosting { 30 } else { 66 }))
    }

    pub(super) fn take_cup_seat(&mut self, i: Id, plan: Plan) {
        let Some((room, _)) = self.cups_offer(i) else {
            // The last chair went while they were on their way.
            self.start(i, Rest, self.get(i).room, 8);
            return;
        };
        let now = self.s.clock.now;
        let hosting = self.cups_game().is_none();
        self.start(i, Personal, room, if hosting { SESSION } else { SESSION - WAIT });
        let a = self.edit(i);
        a.session = None;
        a.activity_reason = plan.why.map(|reason| ActivityReason {
            hall_chair: None,
            act: Personal,
            start: now,
            reason,
        });
        self.s.cups.visits.insert(i, now / 1440);
        let name = self.s.data.people[i].name.clone();
        let seat = Seat { who: i, dice: vec![], started: now };
        let game = if let Some(mut g) = self.s.cups.game.clone() {
            g.seats.push(seat);
            if g.phase == Phase::Waiting {
                g.phase = Phase::Gathering;
                g.deadline = now + GATHER;
            }
            if g.seats.len() == SEATS {
                g.deadline = now + 1;
            }
            let host = g.seats[0].who;
            g.event = self.cups_event(
                i,
                "joined",
                Some(host),
                format!(
                    "{name} pulls up a chair at {}'s dice cups at the Beer Hall.",
                    self.s.data.people[host].name
                ),
                vec![g.event],
            );
            g
        } else {
            let day = now / 1440;
            let before = if self.s.cups.evening.0 == day { self.s.cups.evening.1 } else { 0 };
            self.s.cups.evening = (day, before + 1);
            let event = self.cups_event(
                i,
                "set out",
                None,
                format!("{name} sets out the dice cups at the Beer Hall and waits for company."),
                vec![],
            );
            CupsGame {
                room,
                seats: vec![seat],
                phase: Phase::Waiting,
                round: 0,
                turn: 0,
                bids: vec![],
                shown: None,
                winner: None,
                deadline: now + WAIT,
                waiting: false,
                waited: 0,
                began: 0,
                first_out: None,
                event,
            }
        };
        self.s.cups.game = Some(game);
    }

    fn cups_event(
        &mut self,
        i: Id,
        kind: &str,
        peer: Option<Id>,
        detail: String,
        parents: Vec<u64>,
    ) -> u64 {
        self.log(i, OFFER, kind, peer, detail, Payload::TableGame, parents)
    }

    fn cups_roll(&self, g: &mut CupsGame) {
        let now = self.s.clock.now;
        for (k, seat) in g.seats.iter_mut().enumerate() {
            let n = seat.dice.len();
            seat.dice = (0..n)
                .map(|d| {
                    let salt = now * 97 + u64::from(g.round) * 13 + (k * 5 + d) as u64;
                    1 + (draw(self.s.seed, seat.who, 61_343 + salt) % 6) as u8
                })
                .collect();
            seat.dice.sort_unstable();
        }
        g.bids.clear();
    }

    /// Lets the seats go: everyone still in a chair for this game is free
    /// at `until`.
    fn cups_release(&mut self, g: &CupsGame, until: u64) {
        for seat in &g.seats {
            let a = self.get(seat.who);
            let end = a.end;
            if a.act == Personal
                && a.room == g.room
                && a.start == seat.started
                && end > until
                && self.s.clock.queue.remove(&(end, seat.who))
            {
                self.edit(seat.who).end = until;
                self.s.clock.schedule(until, seat.who);
            }
        }
    }

    fn cups_close(&mut self, mut g: CupsGame) {
        let now = self.s.clock.now;
        self.cup_hand = None;
        g.waiting = false;
        g.phase = Phase::Over;
        g.deadline = now + SHOW;
        self.cups_release(&g, g.deadline);
        self.s.cups.game = Some(g);
    }

    pub(super) fn update_cups(&mut self) {
        let Some(mut g) = self.s.cups.game.clone() else {
            self.cup_hand = None;
            return;
        };
        let now = self.s.clock.now;
        if g.phase == Phase::Over {
            if now >= g.deadline {
                self.s.cups.game = None;
            }
            return;
        }
        if self
            .cup_hand
            .is_some_and(|i| g.seat_of(i).is_none_or(|k| g.phase == Phase::Bidding && g.seats[k].dice.is_empty()))
        {
            self.cup_hand = None;
        }
        // Anyone who has got up from their chair.
        let gone: Vec<usize> = g
            .seats
            .iter()
            .enumerate()
            .filter(|(_, s)| g.phase != Phase::Bidding || !s.dice.is_empty())
            .filter(|(_, s)| {
                let a = self.get(s.who);
                a.end <= now || a.act != Personal || a.room != g.room || a.start != s.started
            })
            .map(|(k, _)| k)
            .collect();
        if !gone.is_empty() {
            let names: Vec<String> =
                gone.iter().map(|&k| self.s.data.people[g.seats[k].who].name.clone()).collect();
            let first = g.seats[gone[0]].who;
            if g.phase == Phase::Bidding {
                for &k in &gone {
                    g.seats[k].dice.clear();
                }
            } else {
                for &k in gone.iter().rev() {
                    g.seats.remove(k);
                }
            }
            let enough = if g.phase == Phase::Bidding { g.alive() >= 2 } else { !g.seats.is_empty() };
            if !enough {
                let detail = if g.phase == Phase::Waiting {
                    format!("{} puts the dice cups away. Nobody joined the table.", names[0])
                } else {
                    format!("{} leaves the dice cups and the game breaks up unfinished.", list(&names))
                };
                g.event = self.cups_event(first, "unfinished", None, detail, vec![g.event]);
                self.cups_close(g);
                return;
            }
            if g.phase == Phase::Bidding {
                g.event = self.cups_event(
                    first,
                    "left the table",
                    None,
                    format!("{} gets up from the dice cups; the others play on.", list(&names)),
                    vec![g.event],
                );
                // The round is rolled again without them.
                g.round += 1;
                g.turn = g.next_alive(gone[0]);
                self.cups_roll(&mut g);
                g.waiting = false;
                g.waited = 0;
                g.deadline = now + TURN;
            } else if g.seats.len() < 2 {
                g.phase = Phase::Waiting;
                g.deadline = now + WAIT / 2;
            }
            g.turn = g.turn.min(g.seats.len() - 1);
            self.s.cups.game = Some(g);
            return;
        }
        if now < g.deadline {
            return;
        }
        match g.phase {
            Phase::Waiting => {
                let host = g.seats[0].who;
                let detail = format!(
                    "{} puts the dice cups away. Nobody joined the table.",
                    self.s.data.people[host].name
                );
                g.event = self.cups_event(host, "unfinished", None, detail, vec![g.event]);
                self.cups_close(g);
            }
            Phase::Gathering => {
                for seat in &mut g.seats {
                    seat.dice = vec![1; DICE as usize];
                }
                g.phase = Phase::Bidding;
                g.round = 1;
                g.began = now;
                g.turn = (draw(self.s.seed, g.seats[0].who, 61_349 + now) % g.seats.len() as u64) as usize;
                self.cups_roll(&mut g);
                g.deadline = now + TURN;
                let names: Vec<String> =
                    g.seats.iter().map(|s| self.s.data.people[s.who].name.clone()).collect();
                let host = g.seats[0].who;
                let peer = g.seats[1].who;
                g.event = self.cups_event(
                    host,
                    "started",
                    Some(peer),
                    format!(
                        "{} sit down to dice cups at the Beer Hall, {} dice under each cup.",
                        list(&names),
                        NUMBER[usize::from(DICE)]
                    ),
                    vec![g.event],
                );
                self.s.cups.game = Some(g);
            }
            Phase::Bidding => {
                let player = g.seats[g.turn].who;
                if self.cup_hand == Some(player) && g.waited < PATIENCE {
                    // The observer has this cup: give them time to think.
                    g.waited += 1;
                    g.waiting = true;
                    g.deadline = now + 1;
                    self.s.cups.game = Some(g);
                    return;
                }
                g.waiting = false;
                g.waited = 0;
                let mv = self.cups_own_move(&g);
                self.cups_move(g, mv);
            }
            Phase::Over => {}
        }
    }

    /// What the resident whose turn it is would do by themselves.
    fn cups_own_move(&self, g: &CupsGame) -> Move {
        let seat = &g.seats[g.turn];
        let read = self.cups_read(seat.who);
        let prev = g.bid().map(|b| (b, g.seats[b.by].dice.len() as u8));
        let roll = draw(
            self.s.seed,
            seat.who,
            61_351 + self.s.clock.now * 7 + g.bids.len() as u64,
        );
        choose(
            &seat.dice,
            g.total(),
            prev,
            self.cups_nerve(seat.who),
            read.and_then(|r| r.tell),
            read.is_some_and(|r| r.doubted),
            roll,
        )
    }

    /// One bid or call, by whoever's hand.
    fn cups_move(&mut self, mut g: CupsGame, mv: Move) {
        let now = self.s.clock.now;
        let seat = g.turn;
        let (count, face) = match mv {
            Move::Bid(count, face) if legal(g.bid(), count, face, g.total()) => (count, face),
            Move::Bid(..) => {
                // Nothing left to raise to: the cups come up instead.
                if g.bid().is_none() {
                    (1, g.seats[seat].dice[0])
                } else {
                    return self.cups_call(g);
                }
            }
            Move::Call if g.bid().is_none() => (1, g.seats[seat].dice[0]),
            Move::Call => return self.cups_call(g),
        };
        g.bids.push(Bid { count, face, by: seat, bare: holds(&g.seats[seat].dice, face) == 0 });
        g.turn = g.next_alive(seat);
        g.deadline = now + TURN;
        self.s.cups.game = Some(g);
    }

    /// The cups are lifted on the last bid.
    fn cups_call(&mut self, mut g: CupsGame) {
        let now = self.s.clock.now;
        let caller = g.turn;
        let bid = g.bid().expect("a call answers a bid");
        let there: u8 = g.seats.iter().map(|s| holds(&s.dice, bid.face)).sum();
        let stood = there >= bid.count;
        let loser = if stood { caller } else { bid.by };
        let (c, b, l) = (g.seats[caller].who, g.seats[bid.by].who, g.seats[loser].who);
        let cn = self.s.data.people[c].name.clone();
        let bn = self.s.data.people[b].name.clone();
        let words =bid_words(bid.count, bid.face);
        let dice = g.seats.iter().map(|s| s.dice.clone()).collect();
        let left = g.seats[loser].dice.len() - 1;
        let after = match left {
            0 => "their last".to_string(),
            1 => "one left".to_string(),
            n => format!("{} left", NUMBER[n]),
        };
        let found = match there {
            0 => "none at all".to_string(),
            n if n == bid.count => format!("exactly {}", NUMBER[usize::from(n.min(12))]),
            n => NUMBER[usize::from(n.min(12))].to_string(),
        };
        let (kind, detail) = if stood {
            (
                "called wrong",
                format!(
                    "{} called {} a liar over {words} at the dice cups, and the cups came up with {found}. That cost {} a die: {after}.",
                    cn, bn, cn
                ),
            )
        } else if bid.bare {
            (
                "caught bluffing",
                format!(
                    "{} bid {words} at the dice cups without one under their own cup, and {} called it: the table showed {found}. That cost {} a die: {after}.",
                    bn, cn, bn
                ),
            )
        } else {
            (
                "called right",
                format!(
                    "{} called {}'s {words} at the dice cups, and the table showed {found}. That cost {} a die: {after}.",
                    cn, bn, bn
                ),
            )
        };
        g.event = self.cups_event(c, kind, Some(b), detail, vec![g.event]);
        let mut said = vec![
            Line { who: b, text: format!("{}.", capital(&words)) },
            Line { who: c, text: self.cups_line(c, 61_361, &CALL) },
        ];
        said.push(if stood {
            Line { who: b, text: self.cups_line(b, 61_363, &STOOD) }
        } else {
            Line { who: b, text: self.cups_line(b, 61_367, &CAUGHT) }
        });
        if stood {
            said.push(Line { who: c, text: self.cups_line(c, 61_369, &WRONG) });
        }
        if let Some(e) = self.s.event_mut(g.event) {
            e.said = said;
        }
        {
            let log = self.s.cups.logs.entry(b).or_default();
            log.called += 1;
            log.caught += u32::from(!stood);
            let log = self.s.cups.logs.entry(c).or_default();
            if stood {
                log.bad_calls += 1;
            } else {
                log.good_calls += 1;
            }
        }
        // Being caught stings a little; catching someone is a small joy.
        let (up, down) = if stood { (b, c) } else { (c, b) };
        let a = self.edit(up);
        a.emotion = (a.emotion + 4).min(1000);
        let a = self.edit(down);
        a.emotion = (a.emotion - 3).max(-1000);
        if !stood && bid.bare {
            self.remember(c, g.event, format!("I caught {} bluffing at the cups.", bn));
            self.remember(b, g.event, format!("{} saw through my bluff at the cups.", cn));
        }
        g.shown = Some(Reveal { bid, caller, there, loser, dice });
        g.seats[loser].dice.pop();
        if g.seats[loser].dice.is_empty() && g.first_out.is_none() {
            g.first_out = Some(l);
        }
        if self.cup_hand == Some(l) && g.seats[loser].dice.is_empty() {
            self.cup_hand = None;
        }
        let late = now >= g.began + PLAY;
        if g.alive() < 2 || late {
            return self.cups_finish(g, late);
        }
        g.round += 1;
        g.turn = if g.seats[loser].dice.is_empty() { g.next_alive(loser) } else { loser };
        self.cups_roll(&mut g);
        g.waiting = false;
        g.waited = 0;
        g.deadline = now + REVEAL + TURN;
        self.s.cups.game = Some(g);
    }

    fn cups_finish(&mut self, mut g: CupsGame, late: bool) {
        let name = |i: Id| self.s.data.people[i].name.clone();
        let most = g.seats.iter().map(|s| s.dice.len()).max().unwrap_or(0);
        let leaders: Vec<Id> =
            g.seats.iter().filter(|s| s.dice.len() == most).map(|s| s.who).collect();
        let everyone: Vec<Id> = g.seats.iter().map(|s| s.who).collect();
        let rounds = g.round;
        let round_words = if rounds == 1 { "one round".to_string() } else { format!("{rounds} rounds") };
        let winner = (leaders.len() == 1).then(|| leaders[0]);
        g.winner = winner;
        let out = g
            .first_out
            .filter(|&i| Some(i) != winner)
            .map_or_else(String::new, |i| format!(" {} was first out.", name(i)));
        let (lead, detail) = match winner {
            Some(w) => {
                let others: Vec<String> =
                    everyone.iter().filter(|&&i| i != w).map(|&i| name(i)).collect();
                let left = match most {
                    1 => "their last die".to_string(),
                    n => format!("{} dice", NUMBER[n]),
                };
                let how = if late { "The table called it a night, and " } else { "" };
                (
                    w,
                    format!(
                        "{how}{} won at dice cups at the Beer Hall against {}, still holding {left} after {round_words}.{out}",
                        name(w),
                        list(&others)
                    ),
                )
            }
            None => (
                leaders[0],
                format!(
                    "The table called it a night at dice cups with {} level after {round_words}.{out}",
                    list(&leaders.iter().map(|&i| name(i)).collect::<Vec<_>>())
                ),
            ),
        };
        let peer = everyone.iter().copied().find(|&i| i != lead);
        g.event = self.cups_event(lead, if winner.is_some() { "won" } else { "level" }, peer, detail, vec![g.event]);
        if let Some(w) = winner {
            let loser = g.first_out.filter(|&i| i != w).or(peer).unwrap_or(w);
            let said = vec![
                Line { who: w, text: self.cups_line(w, 61_373, &WON) },
                Line { who: loser, text: self.cups_line(loser, 61_379, &LOST) },
            ];
            if let Some(e) = self.s.event_mut(g.event) {
                e.said = said;
            }
            self.remember(w, g.event, "I won at the dice cups.".into());
        }
        for &i in &everyone {
            let log = self.s.cups.logs.entry(i).or_default();
            log.games += 1;
            log.wins += u32::from(winner == Some(i));
            let lift = if winner == Some(i) {
                14
            } else if g.first_out == Some(i) {
                2
            } else {
                6
            };
            let event = g.event;
            let agent = self.edit(i);
            agent.emotion = (agent.emotion + lift).min(1000);
            for &peer in everyone.iter().filter(|&&p| p != i) {
                let bond = agent.bonds.entry(peer).or_default();
                bond.familiar += 1;
                if bond.cause == 0 {
                    bond.cause = event;
                }
            }
        }
        self.cups_close(g);
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// "A", "A and B", "A, B and C".
fn list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odds_and_bids() {
        assert!((at_least(3, 1) - (1. - (5f64 / 6.).powi(3))).abs() < 1e-9);
        assert_eq!(at_least(3, 0), 1.);
        assert_eq!(at_least(2, 3), 0.);
        assert!((at_least(2, 2) - 1. / 36.).abs() < 1e-9);
        let b = Some(Bid { count: 2, face: 4, by: 0, bare: false });
        assert!(legal(b, 2, 5, 6));
        assert!(legal(b, 3, 1, 6));
        assert!(!legal(b, 2, 4, 6));
        assert!(!legal(b, 2, 3, 6));
        assert!(!legal(b, 7, 1, 6));
        assert!(!legal(None, 0, 3, 6));
        assert_eq!(bid_words(3, 4), "three fours");
        assert_eq!(bid_words(1, 6), "one six");
        assert_eq!(bid_words(2, 6), "two sixes");
    }

    /// A player calls a bid their own cup makes all but impossible, raises
    /// one they can see is safe, and a tell changes their mind.
    #[test]
    fn choices() {
        let bid = |count, face| Some((Bid { count, face, by: 1, bare: false }, 3));
        for roll in 0..50 {
            for nerve in [20, 50, 80] {
                assert_eq!(choose(&[1, 3, 5], 6, bid(5, 4), nerve, None, false, roll), Move::Call);
                let mv = choose(&[4, 4, 4], 6, bid(2, 4), nerve, None, false, roll);
                assert!(matches!(mv, Move::Bid(c, f) if legal(bid(2, 4).map(|b| b.0), c, f, 6)), "{mv:?}");
                let open = choose(&[2, 2, 6], 6, None, nerve, None, false, roll);
                assert!(matches!(open, Move::Bid(c, _) if (1..=4).contains(&c)), "{open:?}");
            }
            // Two fours against a cup with none: believed from a straight
            // face, called when the bidder gives themselves away.
            let seen = choose(&[1, 1, 2], 6, bid(2, 4), 30, Some(true), false, roll);
            assert_eq!(seen, Move::Call);
        }
    }

    fn evenings(seed: u64, days: u64) -> (Sim, Vec<String>) {
        let mut sim = Sim::new(seed, crate::ISLAND);
        let mut lines = vec![];
        let mut seen = 0;
        for m in 1..=days * 1440 {
            sim.advance(m);
            for e in sim.state().events.iter().filter(|e| e.id > seen && e.system == OFFER) {
                let said: Vec<String> = e
                    .said
                    .iter()
                    .map(|l| format!("{}: \"{}\"", sim.state().data.people[l.who].name, l.text))
                    .collect();
                lines.push(format!(
                    "day {} {:02}:{:02} [{}] {} {}",
                    e.time / 1440 + 1,
                    e.time % 1440 / 60,
                    e.time % 60,
                    e.kind,
                    e.detail,
                    said.join(" ")
                ));
            }
            seen = sim.state().events.back().map_or(seen, |e| e.id);
        }
        (sim, lines)
    }

    /// Residents get a game going by themselves and play it to a winner.
    #[test]
    fn residents_play() {
        let (sim, lines) = evenings(42, 4);
        assert!(lines.iter().any(|l| l.contains("[won]")), "{lines:#?}");
        assert!(lines.iter().any(|l| l.contains("[called right]")), "{lines:#?}");
        assert!(sim.audit().is_empty(), "{:?}", sim.audit());
    }

    #[test]
    #[ignore = "reading aid, 60 s: every game of a week at the cups"]
    fn games() {
        for seed in [42, 7] {
            let (sim, lines) = evenings(seed, 8);
            println!("== seed {seed}");
            for l in &lines {
                println!("{l}");
            }
            let count = |k: &str| lines.iter().filter(|l| l.contains(k)).count();
            println!(
                "set out {} started {} won {} level {} unfinished {} caught {} wrong {} left {}",
                count("[set out]"),
                count("[started]"),
                count("[won]"),
                count("[level]"),
                count("[unfinished]"),
                count("[caught bluffing]") + count("[called right]"),
                count("[called wrong]"),
                count("[left the table]")
            );
            for (i, p) in sim.state().data.people.iter().enumerate() {
                let log = sim.cups_log(i);
                if log.games > 0 {
                    println!("{} nerve {} {:?}", p.name, sim.cups_nerve(i), log);
                }
            }
        }
    }

    /// The observer takes a cup, the table waits at that player's turn, and
    /// the observer's call or bid is the one that is played.
    #[test]
    fn a_hand_at_the_cups() {
        let mut sim = Sim::new(42, crate::ISLAND);
        let mut m = 0;
        let who = loop {
            m += 1;
            sim.advance(m);
            assert!(m < 6 * 1440, "nobody sat down to the cups in six days");
            if let Some(i) = sim.cups_turn() {
                break i;
            }
        };
        assert!(sim.take_cup(who).is_ok());
        let mut plays = 0;
        while sim.cups_game().is_some_and(CupsGame::live) && plays < 40 {
            m += 1;
            sim.advance(m);
            if sim.cups_waiting() == Some(who) {
                let g = sim.cups_game().unwrap().clone();
                assert_eq!(g.seats[g.turn].who, who);
                assert!(sim.cups_play(who, Move::Bid(0, 9)).is_err());
                let before = g.bids.len();
                let mv = match g.bid() {
                    // Raise by one die of whatever they hold, or call.
                    Some(b) if b.count >= 3 => Move::Call,
                    Some(b) => Move::Bid(b.count + 1, g.seats[g.turn].dice[0]),
                    None => Move::Bid(1, g.seats[g.turn].dice[0]),
                };
                assert_eq!(sim.cups_play(who, mv), Ok(()));
                let after = sim.cups_game().unwrap();
                match mv {
                    Move::Call => assert!(after.shown.is_some()),
                    _ => assert_eq!(after.bids.len(), before + 1),
                }
                assert!(sim.cups_waiting().is_none());
                plays += 1;
            }
            assert!(m < 7 * 1440);
        }
        assert!(plays > 0, "the table never waited for the observer");
        assert!(sim.audit().is_empty(), "{:?}", sim.audit());
    }
}
