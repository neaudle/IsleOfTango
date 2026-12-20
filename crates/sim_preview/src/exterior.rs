//! Room-local exterior dimensions shared by the walls, roof and smoke.
use crate::style::{PAINT, SLATE};
use sim_core::Room;

pub const TRIM: u32 = 0xece4d2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    Home,
    Shop,
    Workshop,
    Other,
}

impl Role {
    pub fn of(r: &Room) -> Self {
        match r.key.as_str() {
            "reach-workshop" | "bay-forge" | "bay-kelp-shed" | "kitt-boatshed"
            | "kitt-smokehouse" | "kitt-wash-house" | "alder-grader-shed" => Self::Workshop,
            "reach-cafe" | "reach-co-op-shop" | "reach-cooperative" | "bay-market"
            | "bay-bakery" | "light-store" | "kitt-store" | "alder-pantry" | "alder-kitchen" => {
                Self::Shop
            }
            _ if !r.beds.is_empty() => Self::Home,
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

    pub fn pitch(self) -> f32 {
        match self {
            Self::Home => 35_f32,
            Self::Workshop => 21.,
            _ => 25.,
        }
        .to_radians()
    }

    pub fn rise(self, depth: f32) -> f32 {
        depth * 0.5 * self.pitch().tan()
    }

    // Width, projection beyond the wall. Keep the three metre walk opening clear.
    pub fn porch(self) -> (f32, f32) {
        match self {
            Self::Shop => (13., 3.2),
            Self::Workshop => (7., 2.8),
            _ => (4.2, 1.9),
        }
    }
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
    ] {
        let j = d.rooms.iter().position(|r| r.key == key).unwrap();
        let r = &d.rooms[j];
        assert_eq!(Role::of(r), role);
        assert!((role.rise(r.depth as f32) - rise).abs() < 0.01);
        let x = interior::walls(d, j)[0].canopy_x().unwrap();
        let threshold =
            scene::center(r) + scene::facing(d, j) * Vec3::new(x, 0., r.depth as f32 / 2.);
        assert!(threshold.distance(scene::world(d.door(j).unwrap())) < 0.001);
        assert!(role.porch().0 - 0.8 >= interior::door_width(d, j));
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
