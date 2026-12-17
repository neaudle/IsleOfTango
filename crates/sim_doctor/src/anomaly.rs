//! Behavioural anomaly detectors.
//!
//! Every detector here is a pure state machine over data the kernel already
//! produces, so a finding is reproducible from a seed and testable without a
//! simulation. Detectors never mutate authoritative state.

use serde::{Deserialize, Serialize};
use sim_core::Act;
use std::collections::{BTreeMap, VecDeque};

/// Where a resident was and what it was doing at one sample instant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BehaviourSample {
    pub act: Act,
    pub room: usize,
    pub target: usize,
}

/// Activities that are long or idle by design, so a long streak in one is not a
/// stall: sleep and icon service are chosen for hours at a time, and Wake is the
/// kernel's "scheduled for later" placeholder that every resident starts in.
pub fn waiting(act: Act) -> bool {
    matches!(act, Act::Sleep | Act::Service | Act::Wake)
}

/// True when a resident has held the same activity and destination for `streak`
/// minutes, excluding activities where staying put is the point.
pub fn stalled(now: BehaviourSample, streak: u64, limit: u64) -> bool {
    streak >= limit && !waiting(now.act)
}

/// Counts reversals between two identical activity and room pairs: an inhabitant
/// that keeps starting one plan and being pushed straight back into another.
#[derive(Clone, Debug, Default)]
pub struct ReversalWatch {
    recent: VecDeque<(Act, usize)>,
    pub reversals: u64,
}

impl ReversalWatch {
    /// Records one completed activity and reports the run total at the moment a
    /// new reversal is first seen.
    pub fn completed(&mut self, act: Act, room: usize, limit: u64) -> bool {
        self.recent.push_back((act, room));
        if self.recent.len() > 4 {
            self.recent.pop_front();
        }
        let reversal = self.recent.len() == 4
            && self.recent[0] == self.recent[2]
            && self.recent[1] == self.recent[3]
            && self.recent[0] != self.recent[1];
        // Alternating leisure and conversation in one place is ordinary social time.
        let social_break = reversal
            && self.recent[0].1 == self.recent[1].1
            && matches!(
                (self.recent[0].0, self.recent[1].0),
                (Act::Talk, Act::Personal) | (Act::Personal, Act::Talk)
            );
        if reversal && !social_break {
            self.recent.clear();
            self.reversals += 1;
            return self.reversals == limit;
        }
        false
    }
}

/// Counts consecutive plan failures by one inhabitant, which is how a blocked
/// destination, an unreachable resource or a full room shows up in a long run.
#[derive(Clone, Debug, Default)]
pub struct FailureLoopWatch {
    pub streak: usize,
    pub episodes: usize,
}

impl FailureLoopWatch {
    /// Records one failure and reports the run total the first time a loop of
    /// `limit` consecutive failures is reached.
    pub fn failed(&mut self, limit: usize) -> bool {
        self.streak += 1;
        if self.streak == limit {
            self.episodes += 1;
            return true;
        }
        false
    }
    /// Any completed activity breaks the loop.
    pub fn completed(&mut self) {
        self.streak = 0
    }
}

/// Activities a resident of this kind is expected to attempt at least once.
/// Optional activities such as rest, waiting and helping are excluded on purpose
/// so a genuine absence of a habit is not reported as starvation.
pub fn expected_acts(machine: bool) -> &'static [Act] {
    if machine {
        &[
            Act::Service,
            Act::Work,
            Act::Rest,
            Act::Personal,
            Act::Talk,
            Act::Travel,
        ]
    } else {
        &[
            Act::Sleep,
            Act::Eat,
            Act::Work,
            Act::Personal,
            Act::Talk,
            Act::Travel,
        ]
    }
}

/// Activities never attempted during the observation window.
pub fn starved(machine: bool, attempts: &BTreeMap<Act, u64>) -> Vec<Act> {
    expected_acts(machine)
        .iter()
        .filter(|act| attempts.get(*act).copied().unwrap_or_default() == 0)
        .copied()
        .collect()
}

/// A resident that completed no social activity in the window is a candidate for
/// an isolation finding. Icons converse without being biologically sociable.
pub fn isolated(machine: bool, social: u64) -> bool {
    !machine && social == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use Act::*;

    fn sample(act: Act) -> BehaviourSample {
        BehaviourSample {
            act,
            room: 3,
            target: 3,
        }
    }

    #[test]
    fn a_stall_needs_a_long_streak_outside_rest() {
        assert!(stalled(sample(Work), 400, 360));
        assert!(!stalled(sample(Work), 359, 360));
        assert!(!stalled(sample(Sleep), 5_000, 360));
        assert!(!stalled(sample(Service), 5_000, 360));
        assert!(!stalled(sample(Wake), 5_000, 360));
    }

    #[test]
    fn reversals_need_four_identical_alternations() {
        let mut watch = ReversalWatch::default();
        assert!(!watch.completed(Work, 7, 1));
        assert!(!watch.completed(Travel, 9, 1));
        assert!(!watch.completed(Work, 7, 1));
        assert!(watch.completed(Travel, 9, 1));
        assert_eq!(watch.reversals, 1);
        for _ in 0..2 {
            assert!(!watch.completed(Work, 7, 1));
            assert!(!watch.completed(Travel, 9, 1));
        }
        assert_eq!(
            watch.reversals, 2,
            "a fresh episode needs a new full alternation"
        );
    }

    #[test]
    fn conversations_during_leisure_are_not_route_reversals() {
        let mut watch = ReversalWatch::default();
        for act in [Personal, Talk, Personal, Talk] {
            assert!(!watch.completed(act, 7, 1));
        }
        assert_eq!(watch.reversals, 0);
    }

    #[test]
    fn a_mixed_alternation_is_not_a_reversal() {
        let mut watch = ReversalWatch::default();
        for act in [Work, Travel, Personal, Travel, Work, Travel] {
            watch.completed(act, 7, 1);
        }
        assert_eq!(watch.reversals, 0);
    }

    #[test]
    fn a_repeated_activity_is_not_a_reversal() {
        let mut watch = ReversalWatch::default();
        for _ in 0..8 {
            watch.completed(Eat, 2, 1);
        }
        assert_eq!(watch.reversals, 0);
    }

    #[test]
    fn two_rooms_alternating_between_one_activity_is_a_reversal() {
        let mut watch = ReversalWatch::default();
        for room in [1, 2, 1] {
            assert!(!watch.completed(Travel, room, 1));
        }
        assert!(watch.completed(Travel, 2, 1));
    }

    #[test]
    fn a_failure_loop_is_counted_once_per_episode() {
        let mut watch = FailureLoopWatch::default();
        for _ in 0..3 {
            assert!(!watch.failed(4));
        }
        assert!(watch.failed(4));
        assert!(!watch.failed(6), "a longer loop is the same episode");
        watch.completed();
        assert_eq!(watch.streak, 0);
        assert_eq!(watch.episodes, 1);
    }

    #[test]
    fn untried_activities_are_starvation_for_the_right_kind() {
        let mut attempts = BTreeMap::from([(Eat, 9), (Work, 4), (Personal, 2)]);
        assert_eq!(starved(false, &attempts), [Sleep, Talk, Travel]);
        attempts.insert(Sleep, 1);
        attempts.insert(Talk, 1);
        attempts.insert(Travel, 1);
        assert!(starved(false, &attempts).is_empty());
        assert_eq!(starved(true, &attempts), [Service, Rest]);
    }

    #[test]
    fn only_biological_residents_can_be_isolated() {
        assert!(isolated(false, 0));
        assert!(!isolated(false, 1));
        assert!(!isolated(true, 0));
    }
}
