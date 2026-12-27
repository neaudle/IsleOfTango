//! Keep one completed match through empty days, practice and cancellations.
//! Only minute boundaries need recording. Within each, play is deterministic.
use super::*;
use std::sync::Arc;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Tape {
    pub minutes: Vec<FieldGame>,
    pub highlights: Vec<(u32, Happening)>,
    pub score: [u8; 2],
}

impl Tape {
    /// The checkpoint strictly before the given tick. A goal on the very
    /// last tick belongs to the old minute, before wind and roster changes.
    pub fn before(&self, tick: u32) -> &FieldGame {
        let n = self.minutes.partition_point(|g| g.play.tick < tick);
        &self.minutes[n.saturating_sub(1)]
    }
}

impl Sim {
    pub fn last_match(&self) -> Option<Arc<Tape>> {
        self.s.field_games.last_match.clone()
    }
}

// Store just the tape in saves. Sharing is only needed by the live feed.
pub(super) fn serialize<S: serde::Serializer>(
    tape: &Option<Arc<Tape>>,
    s: S,
) -> Result<S::Ok, S::Error> {
    tape.as_deref().serialize(s)
}

pub(super) fn deserialize<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<Arc<Tape>>, D::Error> {
    Ok(Option::<Tape>::deserialize(d)?.map(Arc::new))
}
