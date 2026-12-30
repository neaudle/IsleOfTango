// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the driver has told the parts that otherwise see to themselves.

use tango_core::game::Game;
use tango_core::kit::Fitting;
use tango_core::rover::Controls;

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

#[test]
fn with_the_dusk_relay_off_the_lamps_wait_to_be_thrown() {
    let mut game = crate::new_game();
    game.clock = 23.0 * 3600.0;
    wait(&mut game, 0.5);
    assert!(game.lights_asked(), "dark, and the relay sees to it");
    game.panel.no_dusk = true;
    wait(&mut game, 0.5);
    assert!(!game.lights_asked() && !game.rover.lamps(game.light()).0);
    game.toggle_lights();
    wait(&mut game, 0.5);
    assert!(game.rover.lamps(game.light()).0, "still there to be thrown by hand");
    (game.panel.fan, game.panel.locks) = (Some(true), Some(false));
    let mut later = crate::new_game();
    later.load(&game.save()).unwrap();
    wait(&mut later, 0.5);
    assert!(later.panel == game.panel && later.lights_asked());
}

/// From when there were switches, meters and relays to wire up, and boxes to
/// buy for them.
#[test]
fn a_save_with_a_wired_panel_loads_with_the_blower_and_locks_seeing_to_themselves() {
    let mut save: serde_json::Value = serde_json::from_str(&crate::new_game().save()).unwrap();
    save["panel"] = serde_json::json!({
        "holes": [["lamps"], ["blower", "lock"], ["heat"], ["air"], ["watts"], [], []],
        "blower": false, "lock": false, "no_dusk": true,
        "relays": [{"sense": "volts", "works": ["lamps"], "dial": 9, "below": true, "off": false, "shut": true}, {}],
    });
    let fitted = save["kit"]["fitted"].as_array_mut().unwrap();
    fitted.extend(["kit-meters", "kit-relays", "kit-locks"].map(serde_json::Value::from));
    save["kit"]["loom"]["relays"] = serde_json::json!("battery");
    save["kit"]["loom"]["lamps"] = serde_json::json!("battery");
    let mut box_on_lid = save["items"][0].clone();
    box_on_lid["kind"] = serde_json::json!("MeterBox");
    box_on_lid["tag"] = serde_json::json!("kit-meters");
    save["items"].as_array_mut().unwrap().push(box_on_lid);

    let mut game = crate::new_game();
    game.load(&save.to_string()).unwrap();
    wait(&mut game, 0.5);
    assert_eq!((game.panel.fan, game.panel.locks, game.panel.no_dusk), (None, None, true));
    assert!(game.kit.has(Fitting::Locks) && !game.kit.fitted.iter().any(|t| t == "kit-meters" || t == "kit-relays"));
    assert!(game.rover.powered());
}

#[test]
fn a_save_with_the_pack_wired_apart_loads_with_its_charge_in_the_battery() {
    let mut game = crate::new_game();
    assert!(game.fit_tagged("kit-pack"));
    game.rover.battery_wh = 60.0;
    let mut save: serde_json::Value = serde_json::from_str(&game.save()).unwrap();
    save["kit"]["loom"]["pack"] = serde_json::Value::Null;
    save["kit"]["pack_wh"] = serde_json::json!(40.0);
    let mut later = crate::new_game();
    later.load(&save.to_string()).unwrap();
    assert!((later.rover.battery_wh - 100.0).abs() < 0.1 && later.kit.pack_wh == 0.0, "{} Wh", later.rover.battery_wh);
}
