/// Upper storeys leave in the ground-floor view. The roof cutaway also hides
/// roof-owned pieces such as gables and exterior chimney stacks.
pub(crate) fn roof_hidden(
    upstairs: bool,
    ground_floor_only: bool,
    roof_owned: bool,
    show_roofs: bool,
    cutaway: bool,
) -> bool {
    (upstairs && ground_floor_only) || (roof_owned && (!show_roofs || cutaway))
}

/// In room coordinates, the front wall is at positive Z. Keep the cutaway
/// open over the canopy and a short approach so the doorway stays in view.
pub(crate) fn at_covered_entrance(
    [x, z]: [f32; 2],
    [half_width, front]: [f32; 2],
    door_x: f32,
    [porch_width, porch_depth]: [f32; 2],
) -> bool {
    (x.abs() <= half_width && z.abs() <= front)
        || ((x - door_x).abs() <= porch_width / 2.
            && (front..=front + porch_depth + 3.).contains(&z))
}

pub(crate) fn same_building(d: &sim_core::Content, cutaway: Option<usize>, room: usize) -> bool {
    let part = &d.rooms[room];
    !part.outdoor
        && part.building != "outside"
        && cutaway
            .and_then(|id| d.rooms.get(id))
            .is_some_and(|target| {
                !target.outdoor && target.town == part.town && target.building == part.building
            })
}
