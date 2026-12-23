//! Landings start at the real shoreline. Harbor props, boarding, and
//! ferry turn-in all share the same pier frame, with no dug inland pool.
use bevy::prelude::*;
use sim_core::{
    Content,
    geography::ground::{CROSSWIND_BERTH_OFFSETS, CROSSWIND_BERTH_X, CROSSWIND_LANDING, Ground},
};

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

    /// Fit a shore-side pocket for small craft on the west side of the pier.
    /// The east face and the water beyond the head stay open for ferries.
    pub fn working_floats(
        self,
        data: &Content,
        ground: &crate::terrain::Surface,
    ) -> Vec<(f32, f32)> {
        let seats = data
            .rooms
            .iter()
            .enumerate()
            .filter(|(i, r)| {
                matches!(r.portal, sim_core::Portal::Ferry)
                    && (*i == self.room || r.parent == self.room)
            })
            .map(|(_, r)| {
                r.ferry
                    .as_ref()
                    .map_or(r.capacity, |service| service.capacity)
            })
            .max()
            .unwrap_or_default();
        let has_working_apron = data
            .rooms
            .iter()
            .any(|r| r.parent == self.room && r.key == "bay-working-apron");
        let half = crate::scene::PIER_WIDTH / 2.;
        let low_water = f64::from(crate::water::LEVEL) - 0.8;
        // Survey from the outer float to the mouth. A shallow bank can
        // shorten the pocket or leave the pier with just its ferry berth.
        let fits = |landward: i32, width: i32| {
            (landward - 3..=if self.reach { 100 } else { 122 }).all(|z| {
                (2..=width + 7).all(|west| {
                    crate::terrain::surface(
                        ground,
                        f64::from(self.shore.x) - f64::from(west),
                        f64::from(self.shore.z) + f64::from(z),
                    ) < low_water
                })
            })
        };
        if seats >= 16 && has_working_apron && fits(55, 26) {
            return vec![(-55., 26. - half), (-86., 26. - half)];
        }
        if fits(66, 12) {
            return vec![(-66., 12. - half)];
        }
        Vec::new()
    }

    /// Keep the ferry's turning space beyond the pier head clear.
    pub fn harbour_mooring(self, rank: usize) -> Option<(Vec3, Vec3)> {
        let distance = *[24., 32., 48., 56., 72., 80.].get(rank)?;
        let scale = if matches!(rank, 0 | 2) {
            Vec3::new(1., 1., 7. / 5.2)
        } else {
            Vec3::ONE
        };
        Some((self.shore + Vec3::new(5.2, 0., distance), scale))
    }

    pub fn head(self) -> Vec3 {
        self.shore
            + Vec3::Z * if self.reach { 86. } else { 107. }
            + Vec3::Y * crate::scene::deck_top()
    }
}

#[derive(Default)]
pub(crate) struct Piers {
    ports: Vec<Pier>,
    pub crosswind: Option<Pier>,
    island: Option<(usize, Vec<Vec3>)>,
}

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
        let island = d
            .rooms
            .iter()
            .position(|r| r.key == "kitt-landing")
            .and_then(|landing| {
                let ferry = d.rooms.iter().position(|r| r.key == "kitt-ferry")?;
                let shore = crate::world(d.anchor(ferry));
                let head = crate::ferry::pier_head(d, &Self::default(), ferry);
                // The ferry uses the south face and turns beyond the head.
                // Reserve the north face and survey the hull and its room to swing.
                let slots = (10..=80)
                    .step_by(10)
                    .map(|x| Vec3::new(head.x + x as f32, 0., shore.z - 4.85))
                    .filter(|slot| {
                        (-4..=4).all(|x| {
                            (-2..=2).all(|z| {
                                ground.height(
                                    f64::from(slot.x) + f64::from(x),
                                    f64::from(slot.z) + f64::from(z),
                                ) < f64::from(crate::water::LEVEL) - 1.2
                            })
                        })
                    })
                    .take(2)
                    .collect();
                Some((landing, slots))
            });
        let crosswind = d
            .rooms
            .iter()
            .enumerate()
            .find(|(_, r)| r.key == CROSSWIND_LANDING)
            .and_then(|(room, r)| {
                let shore = ground.crosswind_shore(r.x, r.y)?;
                Some(Pier {
                    room,
                    shore: Vec3::new(r.x as f32, 0., shore as f32),
                    origin_x: r.x as f32,
                    reach: true,
                })
            });
        Self {
            ports,
            crosswind,
            island,
        }
    }

    pub fn crosswind_slots(&self, room: usize) -> impl Iterator<Item = Vec3> {
        self.crosswind
            .filter(|pier| pier.room == room)
            .into_iter()
            .flat_map(|pier| {
                CROSSWIND_BERTH_OFFSETS.map(|offset| {
                    pier.shore + Vec3::new(CROSSWIND_BERTH_X as f32, 0., offset as f32)
                })
            })
    }

    pub fn crosswind_leg(
        &self,
        room: usize,
        berth: Vec3,
        turn: [f64; 3],
        end: [f64; 3],
    ) -> Option<sim_core::Leg> {
        let pier = self.crosswind.filter(|pier| pier.room == room)?;
        let lane_x = f64::from(pier.shore.x) + sim_core::geography::ground::CROSSWIND_CHANNEL_X;
        Some(sim_core::Leg::new(vec![
            [f64::from(berth.x), f64::from(berth.z), 0.],
            [lane_x, f64::from(berth.z) + 9., 0.],
            turn,
            end,
        ]))
    }

    pub fn island_slots(&self, room: usize) -> &[Vec3] {
        self.island
            .as_ref()
            .filter(|(landing, _)| *landing == room)
            .map_or(&[], |(_, slots)| slots.as_slice())
    }

    pub fn room(&self, i: usize) -> Option<Pier> {
        self.ports.iter().copied().find(|p| p.room == i)
    }

    pub fn origin(&self, x: f32) -> Option<Pier> {
        self.ports.iter().copied().find(|p| p.origin_x == x)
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
    let reach = ports.origin(0.).unwrap();
    assert!(reach.working_floats(&feed.data, &feed.ground).len() <= 1);
    let bay = ports.origin(20000.).unwrap();
    assert_eq!(bay.working_floats(&feed.data, &feed.ground).len(), 2);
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

#[test]
fn crosswind_landing_connects_road_and_two_ordinary_catches() {
    use sim_core::{Payload, Place, Sim, VILLAGE, VoyageStage};

    let feed = crate::Feed::at(42, 0);
    let port = feed
        .fleet
        .piers
        .crosswind
        .expect("surveyed Crosswind landing");
    let room = &feed.data.rooms[port.room];
    assert_eq!(room.name, feed.data.port);
    assert!(
        feed.data
            .approach(port.room, room.parent)
            .iter()
            .any(|&i| feed.data.streets()[i].road)
    );
    let ground = |x, z| crate::terrain::surface(&feed.ground, x, z);
    let low = f64::from(crate::water::LEVEL) - 0.8;
    for dx in [-8., 0., 8.] {
        for dz in [-6., 0., 6.] {
            assert!(ground(room.x + dx, room.y + dz) > f64::from(crate::water::LEVEL) + 1.);
        }
    }
    let sea = feed
        .data
        .rooms
        .iter()
        .position(|r| r.key == "sea-south-shoals")
        .unwrap();
    assert_eq!(feed.data.rooms[sea].parent, port.room);
    let slots: Vec<_> = feed.fleet.piers.crosswind_slots(port.room).collect();
    let skiffs = feed
        .data
        .things
        .iter()
        .filter(|boat| boat.at == port.room && feed.data.thing_kinds[boat.kind].key == "work-skiff")
        .count();
    assert!(
        skiffs >= 2 && slots.len() >= skiffs,
        "a berth for every work skiff"
    );
    // Hulls are 5.2 m long: leave a clear gap between neighbours.
    for pair in slots.windows(2) {
        assert!(pair[0].distance(pair[1]) > 7.);
    }
    for dz in (0..=80).step_by(2) {
        for dx in [-2.9, 0., 2.9] {
            assert!(ground(room.x + dx, f64::from(port.shore.z) + f64::from(dz)) < low);
        }
    }
    for slot in slots {
        assert!((slot.x - port.shore.x).abs() > 4.5);
        let leg = feed
            .fleet
            .piers
            .crosswind_leg(
                port.room,
                slot,
                feed.data.rooms[sea].trail[1],
                feed.data.anchor(sea),
            )
            .unwrap();
        for step in 0..=(leg.length() / 4.).ceil() as usize {
            let (point, _) = leg.sample(step as f64 * 4. / leg.length());
            assert!(
                ground(point[0], point[1]) < low,
                "shallow approach at {point:?}"
            );
        }
    }

    let mut sim = Sim::new(42, VILLAGE);
    let (mut state, agents) = sim.snapshot();
    for boat in &mut state.things {
        if boat.place == Place::Room(port.room) {
            boat.place = Place::Room(room.parent);
        }
    }
    let closed = Sim::restore(state, agents).unwrap();
    let mut returns = std::collections::BTreeMap::new();
    let mut crews = std::collections::BTreeSet::new();
    let mut cutoff = 0;
    for minute in 0..10 * 1440 {
        cutoff = minute;
        sim.advance(minute);
        for actor in 0..sim.state().data.people.len() {
            if sim.voyage(actor).is_some_and(|trip| {
                trip.harbor == port.room
                    && trip.stage == VoyageStage::Returning
                    && trip.catch_kg > 0
            }) {
                returns.entry(actor).or_insert(minute);
            }
        }
        for event in sim
            .state()
            .events
            .iter()
            .rev()
            .take_while(|event| event.time == minute)
        {
            if event.room == port.room
                && event.kind == "landed catch"
                && matches!(event.payload, Payload::Harvest { kg, .. } if kg > 0)
                && let Payload::Harvest {
                    boat: Some(vessel), ..
                } = event.payload
                && let Some(sailing) = returns.remove(&event.actor)
                && crews.insert(event.actor)
            {
                let preview = crate::Feed::at(42, minute);
                assert_eq!(
                    crate::boat::crosswind::delivery(&preview, port.room, vessel)
                        .map(|(crew, _)| crew),
                    Some(event.actor),
                    "the handoff follows the crew and hull from the landed catch"
                );
                eprintln!(
                    "{} returning at minute {sailing}, unloading at minute {minute}",
                    sim.state().data.people[event.actor].name
                );
            }
        }
        if crews.len() >= 2 {
            break;
        }
    }
    assert!(
        crews.len() >= 2,
        "two residents unload naturally at Crosswind"
    );
    let control = crate::Feed::from_sim(42, closed, cutoff);
    for vessel in &control.view.vessels {
        assert!(crate::boat::crosswind::delivery(&control, port.room, vessel.serial).is_none());
    }
    assert!(
        !control
            .view
            .events
            .iter()
            .any(|event| event.room == port.room && event.kind == "landed catch")
    );
}
