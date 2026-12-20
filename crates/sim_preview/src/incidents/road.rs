use super::{Status, Story, Target};
use sim_core::{Event, FreightStage, FreightTruck, Payload, Supply, Vehicle};

pub struct RoadStory<'a> {
    pub story: Story,
    pub stalled: Option<&'a FreightTruck>,
    pub outcome: Option<&'a Event>,
}

pub fn road_story<'a>(fleet: &'a [FreightTruck], events: &'a [Event]) -> Option<RoadStory<'a>> {
    let truck = fleet.iter().find(|truck| truck.vehicle == Vehicle::Truck)?;
    if truck.stage == Some(FreightStage::Stalled)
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

    let recovery = events
        .iter()
        .find(|event| event.system == "freight" && event.kind == "roadside recovery")?;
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
        _ if truck.order == Some(order) && truck.units > 0 => truck.driver.map(Target::Resident),
        _ => arrival.map(|event| Target::Place(event.room)),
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
