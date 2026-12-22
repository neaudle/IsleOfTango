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

    pub fn finishes(self, j: usize) -> (u32, u32) {
        match self {
            Self::Shop => (0xdcd6c6, 0x9c4a35),
            Self::Workshop => (0x7d7468, 0x54717b),
            Self::Home => match j % 10 {
                0 | 5 => (0x7d7468, 0xa83a3a),
                2 | 7 => (0xdcd6c6, 0x9c4a35),
                4 => (0x7d7468, 0xa9ada7),
                1 | 6 => (PAINT[0], SLATE),
                3 => (PAINT[2], SLATE),
                8 => (PAINT[1], SLATE),
                _ => (PAINT[3], SLATE),
            },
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
            let (wall, roof) = role.finishes(j);
            if [0xa83a3a, 0x9c4a35].contains(&roof) {
                assert!([0x7d7468, 0xdcd6c6].contains(&wall));
            }
        }
    }
}
