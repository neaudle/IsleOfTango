//! The things residents do that are worth dropping in on.
//!
//! A [`Pursuit`] is a kind of activity an observer might want to find: who
//! is at it this minute ([`Sim::pursuing`]), and whether the observer can
//! take a hand in it. Nothing here makes anyone do anything; it only reads
//! what each activity's own module already knows.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Pursuit {
    Fishing,
    Range,
    Cooking,
    BoardGame,
    FieldGame,
    Exercise,
}

impl Pursuit {
    pub const ALL: [Pursuit; 6] = [
        Pursuit::Fishing,
        Pursuit::Range,
        Pursuit::Cooking,
        Pursuit::BoardGame,
        Pursuit::FieldGame,
        Pursuit::Exercise,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Pursuit::Fishing => "Fishing from the shore",
            Pursuit::Range => "A round at the target range",
            Pursuit::Cooking => "Cooking for the table",
            Pursuit::BoardGame => "A board game at the café",
            Pursuit::FieldGame => "A game on the field",
            Pursuit::Exercise => "A run or a workout",
        }
    }

    /// The observer can take a hand in this one, not only watch it.
    pub fn playable(self) -> bool {
        matches!(self, Pursuit::Fishing | Pursuit::Range)
    }

    /// What joining is, in a few words.
    pub fn blurb(self) -> &'static str {
        match self {
            Pursuit::Fishing => "Take the rod: strike when the float goes under, then reel.",
            Pursuit::Range => "Take the throws: three at the board each turn.",
            Pursuit::Cooking => "Watch a pot go on for the next meal.",
            Pursuit::BoardGame => "Watch two residents play it out.",
            Pursuit::FieldGame => "Watch the two sides play.",
            Pursuit::Exercise => "Watch someone out on the ridge or the hill path.",
        }
    }

    /// "is fishing", for "Cam Day is fishing".
    pub fn doing(self) -> &'static str {
        match self {
            Pursuit::Fishing => "is fishing",
            Pursuit::Range => "is at the target range",
            Pursuit::Cooking => "is cooking",
            Pursuit::BoardGame => "is at the game table",
            Pursuit::FieldGame => "is on the field",
            Pursuit::Exercise => "is out exercising",
        }
    }
}

impl Sim {
    /// Everyone at this pursuit right now. The first is the one to join:
    /// for a game with turns, whoever is about to play.
    pub fn pursuing(&self, p: Pursuit) -> Vec<Id> {
        let now = self.s.clock.now;
        match p {
            Pursuit::Fishing => {
                let mut v = self.anglers();
                // Someone winding in is no longer worth joining.
                v.retain(|&i| self.rod_block(i).is_none());
                v
            }
            Pursuit::Range => {
                let mut v = self.range_players();
                if let Some(next) = self.range_turn() {
                    v.sort_by_key(|&i| i != next);
                }
                v
            }
            Pursuit::Cooking => {
                let mut v: Vec<Id> = self
                    .s
                    .kitchen
                    .pots
                    .iter()
                    .filter(|p| {
                        p.done.is_none()
                            && now < p.ready
                            && p.how == crate::kitchen::How::Stove
                            && self.get(p.cook).act == Work
                    })
                    .map(|p| p.cook)
                    .collect();
                v.dedup();
                v
            }
            Pursuit::BoardGame => self
                .table_game()
                .filter(|g| g.status.live())
                .map_or(vec![], |g| g.players.into_iter().flatten().collect()),
            Pursuit::FieldGame => self
                .field_game()
                .filter(|g| g.phase.live())
                .map_or(vec![], |g| g.players.into_iter().flatten().collect()),
            Pursuit::Exercise => (0..self.s.data.people.len())
                .filter(|&i| crate::exercise::active(self.get(i)).is_some())
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every pursuit is found on the island within a week, so the list
    /// never offers something that cannot happen.
    #[test]
    #[ignore = "reading aid, 60 s: when each pursuit is first found and how often"]
    fn found() {
        let mut sim = Sim::new(42, crate::ISLAND);
        let mut first = [None; 6];
        let mut minutes = [0u32; 6];
        for m in 1..=7 * 1440 {
            sim.advance(m);
            for (k, p) in Pursuit::ALL.into_iter().enumerate() {
                if !sim.pursuing(p).is_empty() {
                    minutes[k] += 1;
                    first[k].get_or_insert(m);
                }
            }
        }
        for (k, p) in Pursuit::ALL.into_iter().enumerate() {
            println!(
                "{:28} first {:?} (day {:?}), {} minutes of 7 days",
                p.name(),
                first[k].map(|m: u64| format!("{:02}:{:02}", m % 1440 / 60, m % 60)),
                first[k].map(|m| m / 1440 + 1),
                minutes[k]
            );
        }
        assert!(first.iter().all(Option::is_some), "{first:?}");
    }
}
