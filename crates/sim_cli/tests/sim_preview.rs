// Use the preview's visibility rule without linking the graphical application.
#[path = "../../sim_preview/src/roof_cutaway.rs"]
mod roof_cutaway;

use roof_cutaway::{at_covered_entrance, roof_hidden, same_building};
use sim_core::{Sim, VILLAGE};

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
fn roof_owned_pieces_hide_in_the_active_cutaway_but_walls_stay() {
    let sim = Sim::new(42, VILLAGE);
    let data = &sim.state().data;
    let selected = data
        .rooms
        .iter()
        .position(|room| !room.outdoor && room.building != "outside")
        .unwrap();
    let other_building = data
        .rooms
        .iter()
        .position(|room| {
            !room.outdoor
                && room.town == data.rooms[selected].town
                && room.building != "outside"
                && room.building != data.rooms[selected].building
        })
        .unwrap();

    let hidden = |room, roof_owned, show_roofs, cutaway| {
        roof_hidden(
            false,
            false,
            roof_owned,
            show_roofs,
            same_building(data, cutaway, room),
        )
    };

    assert!(hidden(selected, true, true, Some(selected)));
    assert!(!hidden(selected, false, true, Some(selected)));
    assert!(!hidden(other_building, true, true, Some(selected)));
    assert!(!hidden(selected, true, true, None));
    assert!(hidden(selected, true, false, None));
}

#[path = "../../sim_preview/src/speed_keys.rs"]
mod speed_keys;

use bevy_input::keyboard::KeyCode;
use speed_keys::{SPEED_KEYS, speed_for_key};

#[test]
fn speed_for_key_matches_top_bar_order() {
    use KeyCode::*;
    let digits = [
        Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
    ];
    let speeds = [1, 5, 10, 50, 100, 200, 500, 1000, u32::MAX];
    assert!(speeds[..8].windows(2).all(|w| w[0] < w[1]));
    assert_eq!(SPEED_KEYS.map(|(_, speed)| speed), speeds);
    assert_eq!(digits.map(speed_for_key), speeds.map(Some));
}

#[test]
fn speed_for_key_ignores_other_keys() {
    use KeyCode::*;
    for key in [Digit0, Space, KeyF, Escape] {
        assert_eq!(speed_for_key(key), None);
    }
}
