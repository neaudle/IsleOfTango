// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The island's painted pictures, for what people say to one another.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Jetty,
    Depot,
    Mast,
    Sheep,
    Fish,
    Flame,
    /// The player's rover, on its wheels and off them.
    Rover,
    Over,
    Bang,
    Water,
    Hole,
    Rock,
    Parcel,
    Boat,
    Lamp,
    Bolt,
    Hut,
    Peak,
    Rain,
    Sun,
    Heart,
    Laugh,
    Exclaim,
    Question,
    /// Hung over the door of the pub.
    Mug,
    /// The end of a sawn log over a plank.
    Timber,
}
