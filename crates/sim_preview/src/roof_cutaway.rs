/// Upper storeys leave in the ground-floor view. The roof cutaway also hides
/// roof-owned pieces such as gables and exterior chimney stacks.
pub(crate) fn roof_hidden(
    upstairs: bool,
    ground_floor_only: bool,
    roof_owned: bool,
    show_roofs: bool,
    inspecting: bool,
    span: f32,
) -> bool {
    (upstairs && ground_floor_only) || (roof_owned && (!show_roofs || inspecting || span < 45.))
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
