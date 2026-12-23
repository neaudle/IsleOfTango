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
        match d.rooms[room].key.as_str() {
            "reach-workshop" | "bay-forge" | "bay-kelp-shed" | "kitt-boatshed"
            | "kitt-smokehouse" | "kitt-wash-house" | "alder-grader-shed"
            | "drift-sorting-shed" | "switch-fuel-shed" => Self::Workshop,
            "reach-cafe" | "reach-co-op-shop" | "reach-cooperative" | "bay-market"
            | "bay-bakery" | "light-store" | "kitt-store" | "alder-pantry" | "alder-kitchen" => {
                Self::Shop
            }
            _ if d.is_home(room) => Self::Home,
            _ => Self::Other,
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

#[test]
fn street_entrances_follow_the_walk_and_ridges_clear_the_eaves() {
    use crate::{bridge::Feed, interior, scene};
    use bevy::prelude::*;
    let feed = Feed::at(42, 0);
    let d = &feed.data;
    for (key, role, rise) in [
        ("reach-red", Role::Home, 4.90),
        ("reach-co-op-shop", Role::Shop, 5.13),
        ("reach-workshop", Role::Workshop, 4.22),
        ("kitt-cottage-north", Role::Home, 5.60),
        ("kitt-cottage-middle", Role::Home, 2.97),
        ("kitt-cottage-south", Role::Home, 2.97),
        ("alder-sill-house", Role::Home, 5.40),
    ] {
        let j = d.rooms.iter().position(|r| r.key == key).unwrap();
        let r = &d.rooms[j];
        assert_eq!(Role::of(d, j), role);
        let actual_rise = role.rise(r);
        assert!(
            (actual_rise - rise).abs() < 0.01,
            "{key}: expected {rise:.2} m roof rise, got {actual_rise:.2} m"
        );
        let x = interior::walls(d, j)[0].canopy_x().unwrap();
        let threshold =
            scene::center(r) + scene::facing(d, j) * Vec3::new(x, 0., r.depth as f32 / 2.);
        assert!(threshold.distance(scene::world(d.door(j).unwrap())) < 0.001);
        assert!(role.porch(r).0 - 0.8 >= interior::door_width(d, j));
        assert!(x.abs() + role.porch(r).0 / 2. <= r.width as f32 / 2.);
        for person in d
            .people
            .iter()
            .filter(|p| p.home == j && p.machine.is_none())
        {
            assert!(d.bed(person.id).is_some());
            let arrival = d.leg(r.parent, j).points();
            assert!(arrival.contains(&d.door(j).unwrap()));
            assert_eq!(arrival.last(), Some(&d.anchor(j)));
        }
    }
}

#[test]
fn rust_roofs_never_cap_red_walls() {
    for role in [Role::Home, Role::Shop, Role::Workshop, Role::Other] {
        for j in 0..30 {
            let (wall, roof) = role.finishes(j, "reach", "test-house");
            if [0xa83a3a, 0x9c4a35].contains(&roof) {
                assert!([0x7d7468, 0xdcd6c6, 0xd8cfb4, 0xa3927b].contains(&wall));
            }
        }
    }
}

#[test]
fn home_palettes_give_settlements_distinct_weathered_identities() {
    let reach: Vec<_> = ["reach-red", "reach-cream", "reach-teal", "reach-cream-two"]
        .into_iter()
        .map(|building| Role::Home.finishes(0, "reach", building))
        .collect();
    let bay: Vec<_> = ["bay-gray", "bay-cream", "bay-blue", "bay-cream-two"]
        .into_iter()
        .map(|building| Role::Home.finishes(0, "bay", building))
        .collect();
    assert_ne!(reach, bay);
    for town in [
        "reach",
        "bay",
        "light",
        "kittiwake",
        "alder-cut",
        "driftbank",
        "switchback",
    ] {
        let homes: Vec<_> = ["home-0", "home-1", "home-2", "home-3"]
            .into_iter()
            .map(|building| Role::Home.finishes(0, town, building))
            .collect();
        assert!(
            homes
                .iter()
                .map(|pair| pair.0)
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                >= 3
        );
        assert!(
            homes
                .iter()
                .all(|(_, roof)| [SLATE, 0x9c4a35, 0x54717b].contains(roof))
        );
    }
    assert_eq!(
        Role::Home.finishes(0, "light", "light-cottage"),
        Role::Home.finishes(9, "light", "light-cottage")
    );
}
