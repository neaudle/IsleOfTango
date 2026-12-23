use super::{Status, Story, Target};
use sim_core::{Event, FreightStage, FreightTruck, Payload, Supply, Vehicle};
use std::collections::VecDeque;

/// One card for the current or most recently pinned roadside incident.
pub struct RoadStory<'a> {
    pub story: Story,
    pub stalled: Option<&'a FreightTruck>,
    pub outcome: Option<&'a Event>,
}

fn order_of(event: &Event) -> Option<u64> {
    match event.payload {
        Payload::Freight { order, .. } | Payload::Supply { order, .. } => Some(order),
        _ => None,
    }
}

fn stalled_truck(fleet: &[FreightTruck]) -> Option<&FreightTruck> {
    fleet.iter().find(|truck| {
        truck.vehicle == Vehicle::Truck
            && truck.stage == Some(FreightStage::Stalled)
            && truck.units > 0
            && truck.recovery.is_some()
            && truck.order.is_some()
    })
}

/// A bounded projection of the authoritative ring and its existing pin.
/// Parent IDs let a late frame skip unrelated activity, including on first open.
#[derive(Clone, Debug, Default)]
pub struct RoadBeats {
    events: Vec<Event>,
}

impl RoadBeats {
    pub fn read(fleet: &[FreightTruck], history: &VecDeque<Event>, pin: Option<&Event>) -> Self {
        let lookup = |id| {
            history
                .get(history.partition_point(|event| event.id < id))
                .filter(|event| event.id == id)
        };
        let anchor = if let Some(truck) = stalled_truck(fleet) {
            truck.recovery.and_then(|stop| lookup(stop.event))
        } else {
            pin
        };
        let mut cursor = anchor;
        let order = anchor.and_then(order_of);
        let mut events = Vec::new();
        // Intervening calls for help lead back to the breakdown but do not
        // need their own News rows.
        for _ in 0..16 {
            let Some(event) = cursor else { break };
            if matches!(
                event.kind.as_str(),
                "breakdown" | "roadside recovery" | "transfer" | "spoiled" | "deliver"
            ) {
                events.push(event.clone());
            }
            if event.kind == "breakdown" {
                break;
            }
            cursor = event.parents.iter().rev().find_map(|&id| {
                lookup(id).filter(|parent| {
                    parent.id < event.id && parent.system == "freight" && order_of(parent) == order
                })
            });
        }
        events.reverse();
        Self { events }
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn owns(&self, event: &Event) -> bool {
        self.events.iter().any(|beat| beat.id == event.id)
    }
}

pub fn road_story<'a>(fleet: &'a [FreightTruck], beats: &'a RoadBeats) -> Option<RoadStory<'a>> {
    if let Some(truck) = stalled_truck(fleet) {
        return Some(RoadStory {
            story: Story {
                id: truck.order?,
                status: Status::Live,
                target: Some(Target::Resident(truck.recovery?.driver)),
            },
            stalled: Some(truck),
            outcome: None,
        });
    }

    let outcome = beats.events.last()?;
    let order = order_of(outcome)?;
    let (status, target) = match outcome.payload {
        Payload::Supply {
            to,
            stage: Supply::Delivered,
            ..
        } => (Status::Resolved, Some(Target::Place(to))),
        _ if outcome.kind == "spoiled" => (Status::Resolved, None),
        _ => (
            Status::Waiting,
            fleet
                .iter()
                .find(|vehicle| vehicle.order == Some(order) && vehicle.units > 0)
                .and_then(|vehicle| vehicle.driver)
                .map(Target::Resident),
        ),
    };
    Some(RoadStory {
        story: Story {
            id: order,
            status,
            target,
        },
        stalled: None,
        outcome: Some(outcome),
    })
}
