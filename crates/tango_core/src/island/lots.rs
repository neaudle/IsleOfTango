// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Who gets which piece of ground, settled before any of it is dug. Each
//! house then stands on the plot that was dug for it (`world::plots`).

use super::{FOLD_ALONG, FOLD_SOUTH, FORD_HOUSE, HOLM_HOUSE, PEN, RAMSFOLD, SLIP_HOUSE, SPRING_HOUSE, Town, saltgrass, stavewick};
use crate::people::{rooms::TALL, taproom};
use crate::world::plots::Plot;
use crate::world::{Look, Obstacle, Road, World};
use glam::{Vec2, Vec3, Vec3Swizzles};

/// Is there room here for something this far across, off every road?
pub(super) fn clear_of_roads(world: &World, c: Vec2, reach: f32) -> bool {
    world.roads.iter().all(|r| r.pts.iter().all(|p| p.xz().distance(c) > reach + r.half_width + 1.0))
}

/// The streets people live on: whose, the road, the middle of the settlement
/// and how far from it the houses go.
pub(super) fn streets(world: &World) -> Vec<(Town, &Road, Vec2, f32)> {
    Town::ALL
        .into_iter()
        .flat_map(|town| {
            let (_, middle, within) = town.streets();
            town.roads(world).map(move |road| (town, road, middle, within))
        })
        .collect()
}

/// Where the middle of the wool shed is.
pub(super) fn wool_shed() -> Vec2 {
    RAMSFOLD + FOLD_ALONG * 16.5 + FOLD_SOUTH * 14.0
}

/// A house to be built: where, half its footprint, which way its door faces.
#[derive(Clone, Copy)]
pub(super) struct House {
    pub centre: Vec2,
    pub half: Vec2,
    pub yaw: f32,
    pub tint: u8,
    /// Its people have to do with the fishing.
    pub harbour: bool,
    /// Has the usual things standing round it.
    pub yard: bool,
}

impl House {
    /// The house and its porch, on the ground that has been dug for them.
    pub fn stood(&self, world: &World) -> Vec<Obstacle> {
        let Some(plot) = world.plots.all.iter().find(|p| p.centre == self.centre) else {
            return Vec::new();
        };
        // Down past the lowest corner, so nothing shows under it.
        let low = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(x, z)| plot.out(self.half * Vec2::new(x, z)))
            .into_iter()
            .map(|p| world.untrodden(p.x, p.y))
            .fold(plot.floor, f32::min);
        let (top, bottom) = (plot.floor + TALL, low - 0.6);
        let house = Obstacle {
            look: Look::House,
            centre: Vec3::new(self.centre.x, (top + bottom) * 0.5, self.centre.y),
            half: Vec3::new(self.half.x, (top - bottom) * 0.5, self.half.y),
            yaw: self.yaw,
            tint: self.tint,
        };
        std::iter::once(house).chain(plot.boxes()).collect()
    }
}

pub struct Lots {
    pub(super) houses: Vec<House>,
    /// What some of them are called, by where they stand.
    pub(super) names: Vec<(Vec2, &'static str)>,
    /// Sheds out the back: where, which way they face, which paint.
    pub(super) sheds: Vec<(Vec2, f32, u8)>,
    /// All the ground that is spoken for: centre, radius.
    pub(super) taken: Vec<(Vec2, f32)>,
}

impl Lots {
    /// Work out how each house's ground is to be dug.
    pub fn plots(&self, world: &World) -> Vec<Plot> {
        let called = |at: Vec2| self.names.iter().find(|n| n.0 == at).map_or("", |n| n.1);
        self.houses.iter().map(|h| Plot { name: called(h.centre), ..Plot::new(world, h.centre, h.half, h.yaw) }).collect()
    }
}

/// Houses line the street through each settlement, doors to the road, with
/// a second row climbing the slope behind.
pub fn lots(world: &World) -> Lots {
    // What already has its ground: the depot, and in Ramsfold the wool
    // shed, its yard and the sheep pen.
    let mut taken: Vec<(Vec2, f32)> = vec![(Vec2::new(2583.0, 2366.0), 9.0), (wool_shed(), 8.0), (PEN, 9.5), (RAMSFOLD + FOLD_SOUTH * 14.0, 9.0)];
    taken.extend(stavewick::ground());
    let (mut houses, mut sheds) = (Vec::new(), Vec::new());
    // The pub has the best place on the road, and had it first.
    let inn = streets(world).first().and_then(|(_, street, ..)| pub_lot(street));
    taken.extend(inn.map(|h| (h.centre, h.half.length())));
    // Saltgrass is set out house by house.
    let mut names = Vec::new();
    for (k, lot) in saltgrass::lots().into_iter().enumerate() {
        let Some(street) = world.roads.iter().find(|r| r.name == lot.street) else { continue };
        let Some(leg) = street.pts.windows(2).min_by(|a, b| lot.off(a[0].xz()).total_cmp(&lot.off(b[0].xz()))) else { continue };
        let (a, b) = (leg[0].xz(), leg[1].xz());
        let out = lot.out((b - a).normalize());
        let pick = |salt: u32| world.scatter(lot.along as i32, k as i32, salt);
        let half = Vec2::new(3.0 + pick(72) * 0.9, 2.6 + pick(73) * 0.7);
        // No two of them stand quite in line.
        let centre = a + out * (street.half_width + 3.0 + pick(76) * 1.6 + half.y);
        taken.push((centre, half.length()));
        names.push((centre, lot.name));
        let yaw = (-out.x).atan2(-out.y) + (pick(74) - 0.5) * 0.16;
        houses.push(House { centre, half, yaw, tint: (k % 6) as u8, harbour: lot.street == saltgrass::QUAY || saltgrass::keeps(lot.name).contains(&Look::DryRack), yard: true });
    }
    let mut tint = 0u8;
    for (town, street, middle, within) in streets(world).into_iter().filter(|s| s.0 != Town::Saltgrass) {
        // Stavewick has less level ground, and builds closer and steeper on it.
        let (apart, steepest) = if town == Town::Stavewick { (13.0, 0.62) } else { (17.0, 0.4) };
        let mut since = 0.0;
        for pair in street.pts.windows(2) {
            let (a, b) = (pair[0].xz(), pair[1].xz());
            since += a.distance(b);
            if a.distance(middle) > within || since < apart {
                continue;
            }
            since = 0.0;
            let along = (b - a).normalize();
            let uphill = Vec2::new(along.y, -along.x) * if along.x < 0.0 { 1.0 } else { -1.0 };
            for (side, back) in [(1.0, 0.0), (-1.0, 0.0), (1.0, 15.0)] {
                tint = tint.wrapping_add(1);
                let pick = |salt: u32| world.scatter(a.x as i32, a.y as i32 + back as i32, salt + side as u32);
                if pick(71) < 0.28 {
                    continue;
                }
                let half = Vec2::new(3.1 + pick(72) * 1.3, 2.6 + pick(73) * 0.7);
                let out = uphill * side;
                // Below Ramsfold the houses stand back from the climb.
                // Even a full flight of steps leaves a grass shoulder.
                let verge = if town == Town::Ramsfold && a.x < 5360.0 { 5.4 } else { 3.2 };
                let centre = a + out * (street.half_width + verge + half.y + back);
                let reach = half.length();
                if world.ground(centre.x, centre.y).height < 3.0 || world.slope_at(centre.x, centre.y) > steepest || !clear_of_roads(world, centre, reach) {
                    continue;
                }
                if taken.iter().any(|(c, r)| c.distance(centre) < r + reach + 1.5) {
                    continue;
                }
                taken.push((centre, reach));
                // The door is on the local +z wall: turn it to face the street.
                let yaw = (-out.x).atan2(-out.y) + (pick(74) - 0.5) * 0.12;
                houses.push(House { centre, half, yaw, tint: tint % 6, harbour: false, yard: true });
                // Some yards have a shed out the back.
                if back == 0.0 && pick(75) > 0.62 {
                    let spot = centre + out * (half.y + 3.4) + along * (half.x * 0.5);
                    if clear_of_roads(world, spot, 2.8) && taken.iter().all(|(c, r)| c.distance(spot) > r + 3.2) {
                        taken.push((spot, 2.8));
                        sheds.push((spot, yaw + 0.3, (tint + 3) % 6));
                    }
                }
            }
        }
    }
    if world.deck.is_some() {
        // The skipper's house above the west slip, and over the road from
        // it whoever minds the slip.
        houses.push(House { centre: Vec2::new(3527.3, 2511.5), half: Vec2::new(3.3, 2.8), yaw: 0.35, tint: 3, harbour: true, yard: false });
        houses.push(House { centre: SLIP_HOUSE, half: Vec2::new(3.2, 2.7), yaw: 0.12, tint: 4, harbour: true, yard: false });
        // The keepers' house on the holm, its door to the light.
        houses.push(House { centre: HOLM_HOUSE, half: Vec2::new(3.2, 2.6), yaw: -1.6, tint: 0, harbour: true, yard: false });
    }
    if world.spring.is_some() {
        // The bathhouse at the hot spring, its door to the pool.
        houses.push(House { centre: SPRING_HOUSE, half: Vec2::new(3.3, 2.7), yaw: 1.62, tint: 5, harbour: false, yard: false });
    }
    if !world.spans.is_empty() {
        // The road-mender's, across the road from the end of it.
        houses.push(House { centre: FORD_HOUSE, half: Vec2::new(3.2, 2.6), yaw: std::f32::consts::PI, tint: 2, harbour: false, yard: true });
    }
    if Town::Stavewick.on(world) {
        let (centre, half, yaw) = stavewick::bakehouse();
        houses.push(House { centre, half, yaw, tint: 3, harbour: false, yard: false });
    }
    houses.extend(inn);
    Lots { houses, names, sheds, taken }
}

/// Across the road from the depot yard, door to the road like the rest.
fn pub_lot(street: &Road) -> Option<House> {
    const HALF: Vec2 = Vec2::new(5.2, 3.8);
    let over = super::START + Vec2::new(-1.5, 38.0);
    let near = |p: &Vec3| p.xz().distance(over);
    let k = (1..street.pts.len()).min_by(|&a, &b| near(&street.pts[a]).total_cmp(&near(&street.pts[b])))?;
    let (a, b) = (street.pts[k - 1].xz(), street.pts[k].xz());
    let along = (b - a).normalize();
    let out = along.perp() * along.perp().dot(over - b).signum();
    let centre = b + along * (over - b).dot(along) + out * (street.half_width + 3.2 + HALF.y);
    // Nowhere near the depot on an island laid out some other way.
    (centre.distance(over) < 12.0).then_some(House { centre, half: HALF, yaw: (-out.x).atan2(-out.y), tint: taproom::TINT, harbour: false, yard: false })
}
