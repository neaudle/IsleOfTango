//! Activities available to watch or join.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Pursuit {
    Fishing,
    Range,
    Cooking,
    Cups,
    BoardGame,
    FieldGame,
    Ring,
    Exercise,
    Conversation,
}

impl Pursuit {
    pub const ALL: [Pursuit; 9] = [
        Pursuit::Fishing,
        Pursuit::Range,
        Pursuit::Cooking,
        Pursuit::Cups,
        Pursuit::BoardGame,
        Pursuit::FieldGame,
        Pursuit::Ring,
        Pursuit::Exercise,
        Pursuit::Conversation,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Pursuit::Fishing => "Fishing from the shore",
            Pursuit::Range => "A round at the target range",
            Pursuit::Cooking => "Cooking for the table",
            Pursuit::Cups => "Dice cups at the Beer Hall",
            Pursuit::BoardGame => "Tic-tac-toe at the café",
            Pursuit::FieldGame => "Football at Hill path",
            Pursuit::Ring => "The rope by the Hall yard",
            Pursuit::Exercise => "A run or a workout",
            Pursuit::Conversation => "A conversation",
        }
    }

    /// The observer can take a hand in this one, not only watch it.
    pub fn playable(self) -> bool {
        matches!(
            self,
            Pursuit::Fishing | Pursuit::Range | Pursuit::Cooking | Pursuit::Cups | Pursuit::BoardGame
        )
    }

    /// What joining is, in a few words.
    pub fn blurb(self) -> &'static str {
        match self {
            Pursuit::Fishing => "Take the rod: strike when the float goes under, then reel.",
            Pursuit::Range => "Take the bow: three arrows at the target each turn.",
            Pursuit::Cooking => "Take the spoon: choose the dish, season it, then mind the heat.",
            Pursuit::Cups => "Take a cup: bid on dice nobody can see, or call the last bidder a liar.",
            Pursuit::BoardGame => "Play the next turn. Get three in a row to win.",
            Pursuit::FieldGame => "Watch Gold play Blue. Real sides, a real ball, nothing rehearsed.",
            Pursuit::Ring => "Watch two people try to put each other out of the rope. Whoever is left stays in.",
            Pursuit::Exercise => "Watch someone out on the ridge or the hill path.",
            Pursuit::Conversation => "Listen from the first line.",
        }
    }

    /// "is fishing", for "Cam Day is fishing".
    pub fn doing(self) -> &'static str {
        match self {
            Pursuit::Fishing => "is fishing",
            Pursuit::Range => "is at the target range",
            Pursuit::Cooking => "is cooking",
            Pursuit::Cups => "is at the dice cups",
            Pursuit::BoardGame => "is at the game table",
            Pursuit::FieldGame => "is on the field",
            Pursuit::Ring => "is at the rope",
            Pursuit::Exercise => "is out exercising",
            Pursuit::Conversation => "is talking",
        }
    }
}

/// How much surer a resident's own hand is while the observer lends a
/// steady one, in the points their skills are counted in.
pub const STEADY: u32 = 25;

impl Sim {
    /// Whether the observer is lending every resident a steadier hand.
    pub fn steady_hand(&self) -> bool {
        self.steady
    }

    /// The observer's choice to help without taking anything over: while it
    /// is on, a resident seasoning a pot, striking at a bite, reeling or
    /// throwing at the range does so with a surer hand. Nothing is
    /// guaranteed, and what comes of it is as real as ever.
    pub fn set_steady_hand(&mut self, on: bool) {
        self.steady = on;
    }

    pub(crate) fn steady_bonus(&self) -> u32 {
        if self.steady { STEADY } else { 0 }
    }

    /// Everyone at this pursuit right now. The first is the one to join:
    /// for a game with turns, whoever is about to play.
    pub fn pursuing(&self, p: Pursuit) -> Vec<Id> {
        match p {
            Pursuit::Fishing => {
                let mut v = self.anglers();
                // Someone winding in is no longer worth joining.
                v.retain(|&i| self.rod_block(i).is_none());
                v
            }
            Pursuit::Range => {
                // One archer waiting for company is not a round to join yet.
                let Some(next) = self.range_turn() else { return vec![] };
                let mut v = self.range_players();
                v.sort_by_key(|&i| i != next);
                v
            }
            Pursuit::Cooking => self.stove_cooks(),
            Pursuit::Cups => self.cups_players(),
            Pursuit::BoardGame => self
                .table_game()
                .filter(|g| g.status == table_game::TableStatus::Playing)
                .map_or(vec![], |g| {
                    [g.players[g.turn], g.players[1 - g.turn]]
                        .into_iter().flatten().collect()
                }),
            Pursuit::FieldGame => self
                .field_game()
                .filter(|g| g.match_clock().is_some())
                .map_or(vec![], |g| g.players.into_iter().flatten().collect()),
            // The two in the rope first, then whoever is waiting round it.
            Pursuit::Ring => self
                .ring()
                .filter(|g| g.phase == ring::RingPhase::Bouts)
                .map_or(vec![], |g| {
                    let mut v: Vec<Id> = g.people.into_iter().flatten().collect();
                    let pair = g.pair();
                    v.sort_by_key(|i| pair.is_none_or(|p| !p.contains(i)));
                    v
                }),
            // Only the opening minute counts. Keep each pair together
            // and prefer the longer exchange when several start at once.
            Pursuit::Conversation => {
                let now = self.s.clock.now;
                let mut openings: Vec<_> = self.s.events.iter().rev()
                    .take_while(|e| e.time == now)
                    .filter(|e| e.system == "social" && e.kind == "accepted" && e.said.len() >= 2)
                    .filter_map(|e| {
                        let j = e.peer?;
                        let (a, b) = (self.get(e.actor), self.get(j));
                        (matches!(a.act, Act::Talk | Act::Assist) && a.act == b.act
                            && a.partner == Some(j) && b.partner == Some(e.actor)
                            && a.room == e.room && b.room == e.room
                            && a.start == now && b.start == now && now < a.end.min(b.end))
                            .then_some((e.said.len(), [e.actor, j]))
                    })
                    .collect();
                openings.sort_by_key(|(lines, _)| std::cmp::Reverse(*lines));
                openings.into_iter().flat_map(|(_, pair)| pair).collect()
            }
            Pursuit::Exercise => {
                use crate::exercise::{Exercise, active};
                let mut people: Vec<_> = (0..self.s.data.people.len())
                    .filter(|&i| active(self.get(i)).is_some())
                    .collect();
                // The first name is also where Skip to watch lands.
                people.sort_by_key(|&i| {
                    let a = self.get(i);
                    let paired = a.partner.is_some_and(|j| {
                        self.get(j).partner == Some(i) && active(self.get(j)) == Some(Exercise::Run)
                    });
                    (active(a) != Some(Exercise::Run), !paired)
                });
                people
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_steady_hand_is_the_observers_choice() {
        let mut sim = Sim::new(42, crate::VILLAGE);
        assert!(!sim.steady_hand());
        assert_eq!(sim.steady_bonus(), 0);
        let loose = sim.range_spread(0);
        sim.set_steady_hand(true);
        assert_eq!(sim.steady_bonus(), STEADY);
        assert!(sim.range_spread(0) < loose);
        for roll in 0..100 {
            for skill in [15, 40, 65] {
                assert!(
                    crate::stove::mark_by(skill + u64::from(STEADY), roll)
                        >= crate::stove::mark_by(skill, roll)
                );
            }
        }
    }

    /// Every pursuit is found on the island within a week, so the list
    /// never offers something that cannot happen.
    #[test]
    #[ignore = "reading aid, 60 s: when each pursuit is first found and how often"]
    fn found() {
        let mut sim = Sim::new(42, crate::ISLAND);
        let mut first = [None; Pursuit::ALL.len()];
        let mut minutes = [0u32; Pursuit::ALL.len()];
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
