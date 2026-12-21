use super::{Status, Story, Target};
use sim_core::{Event, FreightStage, FreightTruck, Payload, Supply, Vehicle};

pub struct RoadStory<'a> {
    pub story: Story,
    pub stalled: Option<&'a FreightTruck>,
    pub outcome: Option<&'a Event>,
}

pub fn road_story<'a>(
    fleet: &'a [FreightTruck],
    events: &'a [Event],
    pinned: Option<&'a Event>,
) -> Option<RoadStory<'a>> {
    if let Some(truck) = fleet.iter().find(|truck| truck.vehicle == Vehicle::Truck)
        && truck.stage == Some(FreightStage::Stalled)
        && truck.units > 0
        && let Some(stop) = truck.recovery
    {
        return Some(RoadStory {
            story: Story {
                id: truck.order?,
                status: Status::Live,
                target: Some(Target::Resident(stop.driver)),
            },
            stalled: Some(truck),
            outcome: None,
        });
    }

    if let Some(outcome) = pinned
        && let Payload::Supply {
            order,
            to,
            stage: Supply::Delivered,
            ..
        } = outcome.payload
    {
        return Some(RoadStory {
            story: Story {
                id: order,
                status: Status::Resolved,
                target: Some(Target::Place(to)),
            },
            stalled: None,
            outcome: Some(outcome),
        });
    }
    let recovery = pinned.or_else(|| {
        events
            .iter()
            .find(|event| event.system == "freight" && event.kind == "roadside recovery")
    })?;
    let Payload::Freight { order, .. } = recovery.payload else {
        return None;
    };
    let arrival = events.iter().find(|event| {
        event.id > recovery.id
            && (matches!(event.payload, Payload::Supply { order: n, stage: Supply::Delivered, .. } if n == order)
                || (event.system == "freight" && event.kind == "unloading"
                    && matches!(event.payload, Payload::Freight { order: n, .. } if n == order)))
    });
    let target = match arrival.map(|event| &event.payload) {
        Some(Payload::Supply { to, .. }) => Some(Target::Place(*to)),
        _ => fleet
            .iter()
            .find(|vehicle| vehicle.order == Some(order) && vehicle.units > 0)
            .and_then(|vehicle| vehicle.driver)
            .map(Target::Resident)
            .or_else(|| arrival.map(|event| Target::Place(event.room))),
    };
    Some(RoadStory {
        story: Story {
            id: order,
            status: Status::Resolved,
            target,
        },
        stalled: None,
        outcome: Some(arrival.unwrap_or(recovery)),
    })
}
