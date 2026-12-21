//! Landings start at the real shoreline. Harbor props, boarding, and
//! ferry turn-in all share the same pier frame, with no dug inland pool.
use bevy::prelude::*;
use sim_core::{Content, geography::ground::Ground};

#[derive(Clone, Copy)]
pub(crate) struct Pier {
    pub room: usize,
    pub origin_x: f32,
    pub shore: Vec3,
    pub reach: bool,
}

impl Pier {
    /// Adapt the authored dock kit from its original -X axis to south,
    /// straight off the natural coast. Coordinates and headings agree.
    pub fn at(self, p: Vec3) -> Vec3 {
        self.shore + Vec3::new(p.z - 370., p.y, self.origin_x - p.x)
    }

    pub fn rotation(self) -> Quat {
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)
    }

    pub fn head(self) -> Vec3 {
        self.shore
            + Vec3::Z * if self.reach { 86. } else { 107. }
            + Vec3::Y * crate::scene::deck_top()
    }
}

#[derive(Default)]
pub(crate) struct Piers(Vec<Pier>);

impl Piers {
    pub fn new(d: &Content, ground: &Ground) -> Self {
        let mut ports = Vec::new();
        for (settlement, room_key) in [("reach", "reach-harbor"), ("bay", "bay-ferry")] {
            let Some(town) = d.settlements.iter().find(|t| t.key == settlement) else {
                continue;
            };
            let Some(room) = d.rooms.iter().position(|r| r.key == room_key) else {
                continue;
            };
            let r = &d.rooms[room];
            let water = f64::from(crate::water::LEVEL);
            // Find the first waterline followed by a wet corridor, not
            // a dip between rocks. Use the same Ground the harbor renders.
            let wet = |x, z| ground.height(x, z) < water;
            let Some(z) = (0..=100)
                .map(|i| r.y + f64::from(i) * 4.)
                .find(|&z| (0..=12).all(|i| wet(r.x, z + f64::from(i) * 7.)))
            else {
                continue;
            };
            let shore = Vec3::new(r.x as f32, 0., z as f32);
            ports.push(Pier {
                room,
                origin_x: town.origin_x as f32,
                shore,
                reach: settlement == "reach",
            });
        }
        Self(ports)
    }

    pub fn room(&self, i: usize) -> Option<Pier> {
        self.0.iter().copied().find(|p| p.room == i)
    }

    pub fn origin(&self, x: f32) -> Option<Pier> {
        self.0.iter().copied().find(|p| p.origin_x == x)
    }
}

#[test]
fn straight_piers_connect_dry_approaches_to_unmodified_sea() {
    let feed = crate::Feed::at(42, 0);
    let ports = &feed.fleet.piers;
    for (key, x) in [("reach-harbor", 0.), ("bay-ferry", 20000.)] {
        let port = ports
            .origin(x)
            .expect("a straight pier for each working port");
        let room = &feed.data.rooms[port.room];
        assert_eq!(room.key, key);
        let level = f64::from(crate::water::LEVEL);
        let ground = |x, z| crate::terrain::surface(&feed.ground, x, z);
        assert!(ground(room.x, room.y) >= level);
        assert!(f64::from(port.shore.z) > room.y);
        for distance in (10..=86).step_by(4) {
            let z = f64::from(port.shore.z) + f64::from(distance);
            for dx in [-2.8, 0., 2.8] {
                assert!(ground(room.x + dx, z) < level, "{key}: dry deck at {z}");
            }
        }
        let head = port.head();
        assert_eq!(head.x, room.x as f32);
        assert!(ground(head.x as f64, head.z as f64) < level - 1.);
    }
    let bay = ports.origin(20000.).unwrap();
    let route = crate::ferry::lane(&feed.data, ports, bay.room);
    // The ferry must still clear the seabed at the bottom of a spring tide
    // as it turns in from open water.
    let low_water = f64::from(crate::water::LEVEL) - 0.8;
    for metres in 0..=160 {
        let (point, _) = route.sample(1. - f64::from(metres) / route.length());
        let bed = crate::terrain::surface(&feed.ground, point[0], point[1]);
        assert!(bed < low_water, "Bay ferry approach dries at {point:?}");
    }
}
