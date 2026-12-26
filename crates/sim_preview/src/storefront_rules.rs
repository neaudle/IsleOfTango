//! Whether each shop and workshop shows open, sold out or shut from the
//! street, decided from kernel state alone. The `sim_preview` binary draws
//! the shutters, stall, flag and label from this answer; keeping the rule
//! here lets its tests run without the renderer.
use sim_core::{Act, Availability, Content, Id, ServiceReason};
use std::collections::HashSet;

/// A room that keeps a street front: shutters, an open flag and a stall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trade {
    Shop,
    Workshop,
}

/// The one list of trades on the island, by room key.
pub fn trade(d: &Content, room: Id) -> Option<Trade> {
    match d.rooms[room].key.as_str() {
        "reach-workshop"
        | "bay-forge"
        | "bay-kelp-shed"
        | "kitt-boatshed"
        | "kitt-smokehouse"
        | "bay-needle-cove-shed"
        | "kitt-wash-house"
        | "alder-grader-shed"
        | "drift-sorting-shed"
        | "switch-fuel-shed"
        | "mast-bunker-beds"
        | "mast-relay-hut" => Some(Trade::Workshop),
        "reach-cafe" | "reach-co-op-shop" | "reach-cooperative" | "bay-market" | "bay-bakery"
        | "light-store" | "kitt-store" | "alder-pantry" | "alder-kitchen" => Some(Trade::Shop),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Front {
    Shut,
    Open,
    /// Staffed, but the counter has nothing left to sell.
    SoldOut,
}

/// The street front of every room. `poses` is each resident's current room
/// and act; a trade is open while somebody works or assists indoors in its
/// building. Specialty shops follow the kernel's serving flag. Staffed
/// counters at the bakery, café and co-op show sold out when the kernel says
/// they have no stock and shut when it says nobody can serve. The café is
/// also the table-game venue, which stays open while it has a seat to offer.
pub fn fronts(
    d: &Content,
    poses: impl IntoIterator<Item = (Id, Act)>,
    specialty_shops: &[(Id, bool)],
    service_availability: &[(Id, Availability)],
) -> Vec<Front> {
    use Front::*;
    let busy: HashSet<&str> = poses
        .into_iter()
        .filter(|&(_, act)| matches!(act, Act::Work | Act::Assist))
        .filter_map(|(room, _)| d.rooms.get(room))
        .filter(|r| r.building != "outside" && !r.outdoor)
        .map(|r| r.building.as_str())
        .collect();
    let mut open: Vec<_> = d
        .rooms
        .iter()
        .enumerate()
        .map(|(j, r)| {
            if trade(d, j).is_some() && busy.contains(r.building.as_str()) {
                Open
            } else {
                Shut
            }
        })
        .collect();
    for &(room, serving) in specialty_shops {
        open[room] = if serving { Open } else { Shut };
    }
    for &(room, status) in service_availability {
        match d.rooms[room].key.as_str() {
            "bay-bakery" | "reach-cafe" | "reach-co-op-shop" if open[room] == Open => {
                open[room] = match status {
                    Availability::Unavailable(ServiceReason::NoStock) => SoldOut,
                    Availability::Unavailable(
                        ServiceReason::NoStaff
                        | ServiceReason::StaffIll { .. }
                        | ServiceReason::Gale,
                    ) => Shut,
                    _ => Open,
                };
            }
            sim_core::table_game::VENUE => {
                open[room] = if matches!(
                    status,
                    Availability::Available | Availability::Unavailable(ServiceReason::NoSeats)
                ) {
                    Open
                } else {
                    Shut
                };
            }
            _ => {}
        }
    }
    open
}
