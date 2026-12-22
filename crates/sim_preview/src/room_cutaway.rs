use crate::{
    View,
    exterior::Role,
    roof_cutaway::at_covered_entrance,
    scene::{center, facing},
};
use sim_core::Content;

pub(crate) const COVERED_SHOP: &str = "reach-co-op-shop";

pub(crate) fn framed_room(d: &Content, view: &View, resident_room: usize) -> Option<usize> {
    let framed = view
        .story_room
        .or_else(|| view.inspect.then_some(view.room.unwrap_or(resident_room)))
        // Following someone home opens the house like the inspector does, so
        // a meal at the table or turning in is visible without opening it.
        .or_else(|| {
            (view.follow
                && resident_room < d.rooms.len()
                && d.is_home(d.household_room(resident_room)))
            .then_some(resident_room)
        });
    // A travel action's room can be either side of the doorway for the whole
    // leg. Keep the shop open while the tracked position is near its entrance.
    if (view.follow || view.story_room.is_some())
        && let Some(shop) = d.rooms.iter().position(|r| r.key == COVERED_SHOP)
    {
        let r = &d.rooms[shop];
        let local = facing(d, shop).inverse() * (view.aim - center(r));
        let (width, depth) = Role::of(d, shop).porch(r);
        let front = r.depth as f32 / 2.;
        if local.y.abs() < 3.
            && at_covered_entrance(
                [local.x, local.z],
                [r.width as f32 / 2., front],
                r.door_x as f32,
                [width, depth],
            )
        {
            return Some(shop);
        }
        return framed.filter(|&j| j != shop);
    }
    framed
}

/// Only homes that have separate rooms need their internal doors annotated.
pub(crate) fn divided_home(d: &Content, room: usize) -> Option<(usize, Vec<usize>)> {
    let hall = d.household_room(room);
    if !d.is_home(hall) {
        return None;
    }
    let annexes = d.home_annexes(hall);
    (!annexes.is_empty()).then_some((hall, annexes))
}

pub(crate) fn room_aim(d: &Content, room: usize) -> bevy::prelude::Vec3 {
    let hall = d.household_room(room);
    if d.rooms[hall].key == "light-cottage" {
        let annexes = d.home_annexes(hall);
        if !annexes.is_empty() {
            let rear = annexes
                .iter()
                .map(|&j| center(&d.rooms[j]))
                .sum::<bevy::prelude::Vec3>()
                / annexes.len() as f32;
            return center(&d.rooms[hall]).lerp(rear, 0.5);
        }
    }
    center(&d.rooms[room])
}
