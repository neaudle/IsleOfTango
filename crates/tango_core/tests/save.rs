// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use tango_core::game::save::{resume, snapshot};
use tango_core::rover::Controls;

#[test]
fn leaving_mid_turn_keeps_the_whole_island_in_step() {
    let mut uninterrupted = super::new_game();
    let drive = Controls { throttle: 0.85, steer: 0.3, ..Default::default() };
    for _ in 0..145 {
        uninterrupted.tick(&drive, 0.016);
    }
    let saved = snapshot(&uninterrupted).unwrap();
    let mut resumed = resume(&saved).unwrap();
    for _ in 0..90 {
        uninterrupted.tick(&drive, 0.016);
        resumed.tick(&drive, 0.016);
    }
    let expected = snapshot(&uninterrupted).unwrap();
    let actual = snapshot(&resumed).unwrap();
    if actual != expected {
        let i = expected.bytes().zip(actual.bytes()).position(|(a,b)| a != b).unwrap_or(actual.len().min(expected.len()));
        panic!("diverged at {i}: {:?} vs {:?}", expected.get(i.saturating_sub(60)..i+80), actual.get(i.saturating_sub(60)..i+80));
    }
}

#[test]
fn damaged_save_is_rejected_before_loading() {
    let mut data = snapshot(&super::new_game()).unwrap();
    data.pop();
    assert_eq!(resume(&data).err().as_deref(), Some("damaged island save"));
}
