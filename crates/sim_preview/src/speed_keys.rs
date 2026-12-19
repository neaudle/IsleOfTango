use bevy_input::keyboard::KeyCode;

/// The one speed list: top-bar buttons, digit keys and the shortcut table all
/// read it, in this order. Above 100x the worker still advances whole minutes
/// (1000x is about 17 a second), so every stop is a distinct finite pace.
pub(crate) const SPEED_KEYS: [(KeyCode, u32); 9] = [
    (KeyCode::Digit1, 1),
    (KeyCode::Digit2, 5),
    (KeyCode::Digit3, 10),
    (KeyCode::Digit4, 50),
    (KeyCode::Digit5, 100),
    (KeyCode::Digit6, 200),
    (KeyCode::Digit7, 500),
    (KeyCode::Digit8, 1000),
    (KeyCode::Digit9, u32::MAX),
];

pub(crate) fn speed_for_key(key: KeyCode) -> Option<u32> {
    SPEED_KEYS
        .into_iter()
        .find_map(|(digit, speed)| (key == digit).then_some(speed))
}
