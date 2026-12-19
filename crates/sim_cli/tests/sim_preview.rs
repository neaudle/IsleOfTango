// Use the preview's visibility rule without linking the graphical application.
#[path = "../../sim_preview/src/roof_cutaway.rs"]
mod roof_cutaway;

use roof_cutaway::roof_hidden;

#[test]
fn roof_owned_pieces_hide_in_the_close_cutaway_but_walls_stay() {
    let upstairs = false;
    let ground_floor_only = false;
    let stack = true;
    let fixture = false;
    let show_roofs = true;

    assert!(roof_hidden(
        upstairs,
        ground_floor_only,
        stack,
        show_roofs,
        false,
        30.
    ));
    assert!(!roof_hidden(
        upstairs,
        ground_floor_only,
        fixture,
        show_roofs,
        false,
        30.
    ));
    assert!(!roof_hidden(
        upstairs,
        ground_floor_only,
        stack,
        show_roofs,
        false,
        90.
    ));
    assert!(roof_hidden(
        upstairs,
        ground_floor_only,
        stack,
        show_roofs,
        true,
        90.
    ));
}
