//! News and the camera share these IDs and targets. Freight interpretation
//! lives in the road and salt producers; the Relay Yard feeder outage in
//! `power`, which reads the kernel's typed cause links.
mod power;
mod road;
mod salt;

pub use power::{PowerStory, RESOLVED_FOR, power_story};
pub use road::{RoadBeats, road_story};
pub use salt::{salt_owns_event, salt_pickup, salt_story};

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

#[cfg(test)]
mod tests;
