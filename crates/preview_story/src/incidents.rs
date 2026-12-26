//! Incidents the camera and the place pages read: a missed salt delivery
//! and the Relay Yard feeder outage, which reads the kernel's typed cause
//! links.
mod power;
mod salt;

pub use power::{PowerStory, RESOLVED_FOR, power_story};
pub use salt::{salt_owns_event, salt_pickup};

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
