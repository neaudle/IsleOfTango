//! One café table, with a saved board and a clock deadline for each turn.
use super::*;

pub const VENUE: &str = "reach-cafe";
pub const OFFER: &str = "noughts and crosses";
const TURN: u64 = 4;
const WAIT: u64 = 20;
const SHOW: u64 = 20;
const SESSION: u64 = WAIT + 9 * TURN + SHOW;
const LINES: [[usize; 3]; 8] = [
    [0, 1, 2],
    [3, 4, 5],
    [6, 7, 8],
    [0, 3, 6],
    [1, 4, 7],
    [2, 5, 8],
    [0, 4, 8],
    [2, 4, 6],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TableStatus {
    Waiting,
    Playing,
    Won { side: usize, line: [usize; 3] },
    Draw,
    Unfinished,
}

impl TableStatus {
    pub fn live(self) -> bool {
        matches!(self, Self::Waiting | Self::Playing)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableGame {
    pub room: Id,
    pub players: [Option<Id>; 2],
    pub board: [Option<usize>; 9],
    pub last_move: Option<usize>,
    pub turn: usize,
    pub status: TableStatus,
    pub deadline: u64,
    // Each seat belongs to one specific leisure action.
    pub started: [u64; 2],
    event: u64,
}

impl TableGame {
    fn line(&self, side: usize) -> Option<[usize; 3]> {
        LINES
            .into_iter()
            .find(|line| line.iter().all(|&cell| self.board[cell] == Some(side)))
    }

    /// An empty square that would complete a line for this side.
    pub fn wins_at(&self, side: usize, cell: usize) -> bool {
        self.board.get(cell) == Some(&None)
            && LINES.iter().any(|line| {
                line.contains(&cell)
                    && line.iter().all(|&i| i == cell || self.board[i] == Some(side))
            })
    }

    fn move_piece(&mut self, seed: u64) {
        let side = self.turn;
        let mut best = None;
        for cell in 0..9 {
            if self.board[cell].is_some() {
                continue;
            }
            let worth = (
                self.wins_at(side, cell),
                self.wins_at(1 - side, cell),
                draw(
                    seed,
                    self.players[side].unwrap(),
                    self.deadline + cell as u64,
                ),
            );
            if best.is_none_or(|(prior, _)| worth > prior) {
                best = Some((worth, cell));
            }
        }
        let (_, cell) = best.expect("a live board has an open square");
        self.place(cell);
    }

    fn place(&mut self, cell: usize) {
        let side = self.turn;
        self.board[cell] = Some(side);
        self.last_move = Some(cell);
        if let Some(line) = self.line(side) {
            self.status = TableStatus::Won { side, line };
        } else if self.board.iter().all(Option::is_some) {
            self.status = TableStatus::Draw;
        } else {
            self.turn = 1 - side;
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct TableBreak {
    through_day: u64,
    result: Option<u64>,
    drew: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct TableGames {
    pub game: Option<TableGame>,
    // Last visit per resident, and the result that prompted a change of plans.
    visits: BTreeMap<Id, u64>,
    taking_break: BTreeMap<Id, TableBreak>,
}

impl TableGames {
    pub(super) fn validate(
        &self,
        data: &Content,
        agents: &[Agent],
        now: u64,
    ) -> Result<(), String> {
        let Some(game) = self.game else { return Ok(()) };
        let invalid = || "invalid Cafe table game in save".to_owned();
        if game.deadline <= now
            || game.turn > 1
            || game.players[0].is_none()
            || game.players[0] == game.players[1]
            || !data.rooms.get(game.room).is_some_and(|r| r.key == VENUE)
            || game.board.iter().flatten().any(|&side| side > 1)
            || game
                .last_move
                .is_some_and(|cell| game.board.get(cell).is_none_or(Option::is_none))
            || game.status == TableStatus::Playing
                && (game.players[1].is_none()
                    || game.board.iter().all(Option::is_some)
                    || game.line(0).is_some()
                    || game.line(1).is_some())
        {
            return Err(invalid());
        }
        if let TableStatus::Won { side, line } = game.status
            && (side > 1 || game.line(side) != Some(line) || game.players[1].is_none())
        {
            return Err(invalid());
        }
        for (slot, player) in game.players.into_iter().enumerate() {
            if let Some(i) = player {
                let a = agents.get(i).ok_or_else(invalid)?;
                if game.status.live()
                    && (a.room != game.room || a.act != Personal || a.start != game.started[slot])
                {
                    return Err(invalid());
                }
            }
        }
        Ok(())
    }
}

impl Sim {
    pub fn table_game(&self) -> Option<TableGame> {
        self.s.table_games.game
    }

    /// Play immediately for the resident whose turn was shown. A delayed
    /// click must never land on a later board, even for the same players.
    pub fn table_play(&mut self, shown: TableGame, who: Id, cell: usize) -> bool {
        if self.table_game() != Some(shown)
            || shown.status != TableStatus::Playing
            || shown.players[shown.turn] != Some(who)
            || shown.board.get(cell) != Some(&None)
        {
            return false;
        }
        let mut game = shown;
        game.place(cell);
        self.after_table_move(game);
        true
    }

    fn after_table_move(&mut self, mut game: TableGame) {
        if game.status.live() {
            game.deadline = self.s.clock.now + TURN;
            self.s.table_games.game = Some(game);
        } else {
            self.finish_table_game(game);
        }
    }

    pub(super) fn table_deadline(&self) -> u64 {
        self.table_game().map_or(u64::MAX, |game| game.deadline)
    }

    pub(super) fn table_offer(&self, i: Id) -> Option<(Id, i32)> {
        let room = self.table_venue?;
        let now = self.s.clock.now;
        let day = now / 1440;
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let waiting = self
            .table_game()
            .is_some_and(|g| g.status == TableStatus::Waiting);
        if self
            .table_game()
            .is_some_and(|g| g.status != TableStatus::Waiting || g.players[0] == Some(i))
            || self.s.table_games.visits.get(&i) == Some(&day)
            || self
                .s
                .table_games
                .taking_break
                .get(&i)
                .is_some_and(|pause| day <= pause.through_day)
            || self.s.data.district(a.room) != self.s.data.district(room)
            || now % 1440 < self.leisure_hour(i)?
            || now % 1440 + SESSION > 1320
            || a.hunger >= 220
            || a.fatigue >= 850
            || p.dislikes == OFFER
            || (!waiting && p.social < 45)
        {
            return None;
        }
        // The free chair is especially appealing to somebody already nearby.
        Some((room, p.social / 4 + if waiting { 64 } else { 30 }))
    }

    pub(super) fn take_table_seat(&mut self, i: Id, plan: Plan) {
        let Some((room, _)) = self.table_offer(i) else {
            // Two residents can choose the last chair in the same decision batch.
            self.start(i, Rest, self.get(i).room, 8);
            return;
        };
        let now = self.s.clock.now;
        self.start(i, Personal, room, SESSION);
        // A match has its own score and reactions, separate from hobby practice.
        let a = self.edit(i);
        a.session = None;
        a.activity_reason = plan.why.map(|reason| ActivityReason {
            hall_chair: None,
            act: Personal,
            start: now,
            reason,
        });
        self.s.table_games.visits.insert(i, now / 1440);
        let name = &self.s.data.people[i].name;
        let game = if let Some(mut game) = self.table_game() {
            let host = game.players[0].unwrap();
            game.players[1] = Some(i);
            game.started[1] = now;
            game.status = TableStatus::Playing;
            game.deadline = now + TURN;
            game.event = self.table_event(
                i,
                "started",
                Some(host),
                format!(
                    "{} and {name} sit down to noughts and crosses at the Cafe.",
                    self.s.data.people[host].name
                ),
                vec![game.event],
            );
            game
        } else {
            let event = self.table_event(
                i,
                "waiting",
                None,
                format!("{name} sets out noughts and crosses at the Cafe and waits for company."),
                vec![],
            );
            TableGame {
                room,
                players: [Some(i), None],
                board: [None; 9],
                last_move: None,
                turn: 0,
                status: TableStatus::Waiting,
                deadline: now + WAIT,
                started: [now, 0],
                event,
            }
        };
        self.s.table_games.game = Some(game);
    }

    fn table_event(
        &mut self,
        i: Id,
        kind: &str,
        peer: Option<Id>,
        detail: String,
        parents: Vec<u64>,
    ) -> u64 {
        self.log(i, OFFER, kind, peer, detail, Payload::TableGame, parents)
    }

    fn leave_unfinished(&mut self, mut game: TableGame, i: Id, replacing: bool) {
        let detail = if game.status == TableStatus::Waiting {
            format!(
                "{} puts the pieces aside. Nobody joined the table.",
                self.s.data.people[i].name
            )
        } else {
            format!(
                "{} leaves the table. The game is unfinished.",
                self.s.data.people[i].name
            )
        };
        self.table_event(i, "unfinished", None, detail, vec![game.event]);
        game.status = TableStatus::Unfinished;
        game.deadline = self.s.clock.now + SHOW;
        self.release_after(game, replacing.then_some(i), self.s.clock.now + 8);
        self.s.table_games.game = Some(game);
    }

    // Release only actions started for these seats, leaving later actions alone.
    fn release_after(&mut self, game: TableGame, except: Option<Id>, until: u64) {
        for (slot, player) in game.players.into_iter().enumerate() {
            let Some(i) = player.filter(|&i| Some(i) != except) else {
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

    pub(super) fn leave_table_game(&mut self, i: Id) {
        if let Some(game) = self
            .table_game()
            .filter(|g| g.status.live() && g.players.contains(&Some(i)))
        {
            self.leave_unfinished(game, i, true);
        }
    }

    pub(super) fn update_table_game(&mut self) {
        let now = self.s.clock.now;
        let Some(mut game) = self.table_game() else {
            return;
        };
        if game.status.live()
            && let Some(i) = game.players.into_iter().flatten().find(|&i| {
                let a = self.get(i);
                a.end <= now || a.act != Personal || a.room != game.room
            })
        {
            self.leave_unfinished(game, i, false);
            return;
        }
        if now < game.deadline {
            return;
        }
        match game.status {
            TableStatus::Waiting => self.leave_unfinished(game, game.players[0].unwrap(), false),
            TableStatus::Playing => {
                game.move_piece(self.s.seed);
                self.after_table_move(game);
            }
            _ => self.s.table_games.game = None,
        }
    }

    fn finish_table_game(&mut self, mut game: TableGame) {
        let [x, o] = game.players.map(Option::unwrap);
        let people = &self.s.data.people;
        match game.status {
            TableStatus::Won { side, .. } => {
                let winner = [x, o][side];
                let loser = [o, x][side];
                game.event = self.table_event(winner, "won", Some(loser),
                    format!("{} grins after making three in a row at the Cafe. {} sighs and puts the pieces down, 1–0.",
                        people[winner].name, people[loser].name), vec![game.event]);
                self.table_mood(winner, 16);
                self.table_mood(loser, -8);
                self.take_break_from_table(loser, game.event, false);
            }
            TableStatus::Draw => {
                game.event = self.table_event(
                    x,
                    "draw",
                    Some(o),
                    format!(
                        "{} and {} laugh as the board fills up. A 0–0 draw at the Cafe.",
                        people[x].name, people[o].name
                    ),
                    vec![game.event],
                );
                self.table_mood(x, 6);
                self.table_mood(o, 6);
                self.take_break_from_table(o, game.event, true);
            }
            _ => unreachable!("only a scored board ends a match"),
        }
        game.deadline = self.s.clock.now + SHOW;
        self.release_after(game, None, game.deadline);
        self.s.table_games.game = Some(game);
    }

    fn table_mood(&mut self, i: Id, lift: i32) {
        let a = self.edit(i);
        a.emotion = (a.emotion + lift).clamp(-1000, 1000);
    }

    fn take_break_from_table(&mut self, i: Id, result: u64, drew: bool) {
        self.s.table_games.taking_break.insert(
            i,
            TableBreak {
                through_day: self.s.clock.now / 1440 + 1,
                result: Some(result),
                drew,
            },
        );
    }

    pub(super) fn note_table_break(&mut self, i: Id, plan: &Plan) {
        if plan.act != Personal
            || !plan
                .why
                .as_ref()
                .is_some_and(|why| why.provider == "leisure")
        {
            return;
        }
        let Some(pause) = self.s.table_games.taking_break.get_mut(&i) else {
            return;
        };
        let Some(parent) = pause
            .result
            .take()
            .filter(|_| self.s.clock.now / 1440 <= pause.through_day)
        else {
            return;
        };
        let after = if pause.drew { "the draw" } else { "a loss" };
        let pastime = self
            .get(i)
            .session
            .map(|h| self.s.data.hobby(h).name.as_str());
        let choice = pastime.map_or_else(
            || format!("takes a quiet hour at {}", self.s.data.rooms[plan.to].name),
            |name| format!("spends the next free hour on {name}"),
        );
        self.table_event(
            i,
            "changed plans",
            None,
            format!(
                "{} {choice} after {after} at noughts and crosses.",
                self.s.data.people[i].name
            ),
            vec![parent],
        );
    }
}
