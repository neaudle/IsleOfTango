// Use the preview's visibility rule without linking the graphical application.
#[path = "../../sim_preview/src/roof_cutaway.rs"]
mod roof_cutaway;

use roof_cutaway::{at_covered_entrance, roof_hidden};

#[test]
fn co_op_cutaway_spans_the_covered_threshold() {
    let covered = |x, z| at_covered_entrance([x, z], [16., 11.], 1., [13., 3.2]);
    assert!(covered(1., 10.9));
    assert!(covered(1., 11.1));
    assert!(covered(1., 14.2));
    assert!(!covered(1., 18.));
    assert!(!covered(8., 12.));
}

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
