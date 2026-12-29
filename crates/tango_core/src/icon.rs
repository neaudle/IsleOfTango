// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The island's painted pictures. The job boards and what people say to
//! one another use the same ones, so learning either teaches the other.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Jetty,
    Depot,
    Mast,
    Sheep,
    Fish,
    Flame,
    Grain,
    Wool,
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
    /// The lighthouse on the holm.
    Light,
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
    /// With a slice out of it.
    Pie,
    /// The end of a sawn log over a plank.
    Timber,
    Loaf,
}
