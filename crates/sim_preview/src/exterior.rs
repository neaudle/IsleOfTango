//! Room-local exterior dimensions shared by the walls, roof and smoke.
use crate::style::{PAINT, SLATE};
use sim_core::{Content, Id, Room};

pub const TRIM: u32 = 0xece4d2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    Home,
    Shop,
    Workshop,
    Other,
}

impl Role {
    pub fn of(d: &Content, room: Id) -> Self {
        use sim_preview::storefront::{Trade, trade};
        match trade(d, room) {
            Some(Trade::Workshop) => Self::Workshop,
            Some(Trade::Shop) => Self::Shop,
            None if d.is_home(room) => Self::Home,
            None => Self::Other,
        }
    }

    /// Weathered wall and roof colours belong to a settlement, not to a
    /// global index into the content file. Keep some variation house to house,
    /// but let a cluster read as one place when it is seen from the island.
    pub fn finishes(self, j: usize, town: &str, building: &str) -> (u32, u32) {
        match self {
            Self::Shop => (0xdcd6c6, 0x9c4a35),
            Self::Workshop => (0x7d7468, 0x54717b),
            Self::Home => {
                // Each palette borrows the same low-chroma pigments used
                // across the island, but gives a town its own recognizable
                // balance. Roofs stay salt-faded slate or russet, not a bright
                // checkerboard. The sequence is stable with content order.
                let homes: [[(u32, u32); 4]; 7] = [
                    // Leave most walls quiet. One local paint note and one
                    // warm roof are enough to make the village recognizable
                    // without turning it into a row of toy houses.
                    // Reach: older civic centre, with a brick-red accent.
                    [
                        (0x7d7468, SLATE),
                        (0xd8cfb4, 0x9c4a35),
                        (0xa8503e, SLATE),
                        (0xd8cfb4, SLATE),
                    ],
                    // Bay: working waterfront; tide teal and harbour blue.
                    [
                        (0x7d7468, SLATE),
                        (0xd8cfb4, 0x9c4a35),
                        (0x4f7f7c, SLATE),
                        (0xd8cfb4, SLATE),
                    ],
                    // Light: fog-station grey and softened blue.
                    [
                        (0x7d7468, SLATE),
                        (0xd8cfb4, 0x9c4a35),
                        (0x5f84a2, SLATE),
                        (0xd8cfb4, SLATE),
                    ],
                    // Kittiwake: weathered cottages among rock and sea.
                    [
                        (0x7d7468, SLATE),
                        (0xd8cfb4, 0x9c4a35),
                        (0xc29a52, SLATE),
                        (0xd8cfb4, SLATE),
                    ],
                    // Alder Cut: heath greens beside pale, peat-worn boards.
                    [
                        (0x7d7468, SLATE),
                        (0xd8cfb4, 0x9c4a35),
                        (0x66724f, SLATE),
                        (0xd8cfb4, SLATE),
                    ],
                    // Driftbank: strand-grey, driftwood and washed clay.
                    [
                        (0x7d7468, SLATE),
                        (0xd8cfb4, 0x9c4a35),
                        (0x84403c, SLATE),
                        (0xd8cfb4, SLATE),
                    ],
                    // Switchback: sheltered slope and weathered blue.
                    [
                        (0x7d7468, SLATE),
                        (0xd8cfb4, 0x9c4a35),
                        (0x5f84a2, SLATE),
                        (0xd8cfb4, SLATE),
                    ],
                ];
                let palette = match town {
                    "reach" => &homes[0],
                    "bay" => &homes[1],
                    "light" => &homes[2],
                    "kittiwake" => &homes[3],
                    "alder-cut" => &homes[4],
                    "driftbank" => &homes[5],
                    "switchback" => &homes[6],
                    _ => &homes[0],
                };
                let slot = building.bytes().fold(0_u32, |hash, byte| {
                    hash.wrapping_mul(31).wrapping_add(u32::from(byte))
                }) as usize
                    % palette.len();
                palette[slot]
            }
            Self::Other => (PAINT[j % PAINT.len()], SLATE),
        }
    }

    pub fn pitch(self, room: &Room) -> f32 {
        match self {
            Self::Home
                if matches!(
                    room.key.as_str(),
                    "kitt-cottage-middle" | "kitt-cottage-south"
                ) =>
            {
                23_f32
            }
            Self::Home if room.key == "alder-sill-house" => 42_f32,
            Self::Home => 35_f32,
            Self::Workshop if room.key == "switch-fuel-shed" => 34.,
            Self::Workshop => 21.,
            _ => 25.,
        }
        .to_radians()
    }

    pub fn rise(self, room: &Room) -> f32 {
        room.depth as f32 * 0.5 * self.pitch(room).tan()
    }

    // Width, projection beyond the wall. Keep the three metre walk opening clear.
    pub fn porch(self, room: &Room) -> (f32, f32) {
        match self {
            Self::Home if room.key == "alder-sill-house" => (7., 2.8),
            Self::Home if room.key == "kitt-cottage-north" => (9., 2.8),
            Self::Shop => (13., 3.2),
            Self::Workshop => (7., 2.8),
            _ => (4.2, 1.9),
        }
    }
}

/// The exterior kit only builds a canopy at a ground-floor exterior door.
pub(crate) fn door_canopy(d: &Content, j: Id) -> Option<(f32, f32)> {
    let r = &d.rooms[j];
    (r.z == 0.
        && !r.outdoor
        && r.building != "outside"
        && d.rooms[r.parent].building != r.building
        && d.door(j).is_some()
        && crate::interior::wall_height(d, j) < 4.)
        .then(|| Role::of(d, j).porch(r))
}
