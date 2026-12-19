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
