//! The Relay Yard feeder outage as the frame has it.
use crate::bridge::Feed;
use preview_story::incidents::{PowerStory, power_story};

/// The story as the frame has it: the record, the grid's present answer and
/// whoever is doing repair work right now.
pub(crate) fn read(feed: &Feed) -> Option<PowerStory<'_>> {
    let f = &feed.view;
    let worker = (0..f.poses.len()).find(|&i| f.reach_power.repair_activity(i).is_some());
    power_story(
        &f.events,
        f.reach_power.room_powered(sim_core::power::WORKSHOP),
        worker,
        f.minute,
    )
}
