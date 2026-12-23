use super::{Status, Story, Target};
use sim_core::{CarriedPart, Event, FreightTruck, MissedFreight, Payload, Vehicle};

pub struct SaltStory {
    pub story: Story,
    pub shop: usize,
    pub vehicle: Option<Vehicle>,
}

pub fn salt_pickup(
    miss: &MissedFreight,
    carried: impl FnOnce(usize) -> Option<CarriedPart>,
) -> Option<&Event> {
    let event = miss.pickup.as_ref()?;
    let Payload::Supply { from, to, part, .. } = event.payload else {
        return None;
    };
    (miss.delivery.is_none()
        && carried(event.actor).is_some_and(|trip| {
            (trip.from, trip.to, trip.part, trip.lifted) == (from, to, part, event.time)
        }))
    .then_some(event)
}

pub fn salt_story(
    miss: &MissedFreight,
    fleet: &[FreightTruck],
    carried: impl FnOnce(usize) -> Option<CarriedPart>,
) -> Option<SaltStory> {
    let Payload::Freight { to: shop, .. } = miss.delay.payload else {
        return None;
    };
    let mut vehicle = None;
    let (status, target) = if let Some(delivery) = &miss.delivery {
        let place = match delivery.payload {
            Payload::Supply { to, .. } => to,
            _ => delivery.room,
        };
        (Status::Resolved, Some(Target::Place(place)))
    } else if let Some(pickup) = salt_pickup(miss, carried) {
        (Status::Live, Some(Target::Resident(pickup.actor)))
    } else if let Some((truck, driver)) = fleet.iter().find_map(|truck| {
        let has_load = (truck.order == Some(miss.order) && truck.units > 0)
            || truck
                .then
                .is_some_and(|drop| drop.order == miss.order && drop.units > 0);
        has_load.then_some(truck).zip(truck.driver)
    }) {
        vehicle = Some(truck.vehicle);
        (Status::Live, Some(Target::Resident(driver)))
    } else {
        (Status::Waiting, None)
    };
    Some(SaltStory {
        story: Story {
            id: miss.delay.id,
            status,
            target,
        },
        shop,
        vehicle,
    })
}

/// The pinned salt story owns these events; they remain available in the Log.
pub fn salt_owns_event(miss: Option<&MissedFreight>, event: &Event) -> bool {
    matches!(event.payload, Payload::Freight { order, .. } | Payload::Supply { order, .. }
        if miss.is_some_and(|miss| miss.order == order))
}
