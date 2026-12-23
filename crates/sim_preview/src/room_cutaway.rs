use crate::{
    View,
    exterior::Role,
    roof_cutaway::at_covered_entrance,
    scene::{center, facing},
};
use sim_core::Content;

pub(crate) const COVERED_SHOP: &str = "reach-co-op-shop";

pub(crate) fn framed_room(
    d: &Content,
    view: &View,
    poses: &[crate::bridge::Pose],
) -> Option<usize> {
    let selected = || {
        if view.peek_ferry.is_some() {
            return None;
        }
        match view.peek {
            Some(crate::finder::Target::Place(room)) => Some(room),
            Some(crate::finder::Target::Resident(id)) => poses.get(id).map(|p| p.room),
            None => view
                .room
                .or_else(|| poses.get(view.selected).map(|p| p.room)),
        }
    };
    let framed = if let Some(active) = &view.embodiment {
        match active.subject {
            crate::spirit::Subject::Resident(id) if view.cut => poses.get(id).map(|pose| pose.room),
            _ => None,
        }
    } else if view.cut {
        selected()
    } else {
        view.story_room
    };
    // A travel action's room can be either side of the doorway for the whole
    // leg. Keep the tour's shop cutaway aligned with the covered entrance.
    if !view.cut
        && view.story_room.is_some()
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
