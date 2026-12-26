use sim_core::{CarriedPart, Event, MissedFreight, Payload};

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

/// The pinned salt story owns these events; they remain available in the Log.
pub fn salt_owns_event(miss: Option<&MissedFreight>, event: &Event) -> bool {
    matches!(event.payload, Payload::Freight { order, .. } | Payload::Supply { order, .. }
        if miss.is_some_and(|miss| miss.order == order))
}
