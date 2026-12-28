//! Incidents the camera and place pages read.
mod power;

pub use power::{PowerStory, RESOLVED_FOR, power_story};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Resident(usize),
    Place(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Live,
    Waiting,
    Resolved,
}

pub struct Story {
    pub id: u64,
    pub status: Status,
    pub target: Option<Target>,
}
