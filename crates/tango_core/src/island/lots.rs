// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Who gets which piece of ground, settled before any of it is dug. Each
//! house then stands on the plot that was dug for it (`world::plots`).

use super::saltgrass;
use crate::homes::{self, Kind, TALL};
use crate::world::plots::Plot;
use crate::world::{Look, Obstacle, Road, World};
use glam::{Vec2, Vec3, Vec3Swizzles};

/// Is there room here for something this far across, off every road?
pub(super) fn clear_of_roads(world: &World, c: Vec2, reach: f32) -> bool {
    world.roads.iter().all(|r| r.pts.iter().all(|p| p.xz().distance(c) > reach + r.half_width + 1.0))
}

/// The streets people live on, the one past the depot first.
pub(super) fn streets(world: &World) -> Vec<&Road> {
    saltgrass::STREETS.iter().filter_map(|name| world.roads.iter().find(|r| r.name == *name)).collect()
}

/// A house to be built: where, half its footprint, which way its door faces.
#[derive(Clone, Copy)]
pub(super) struct House {
    pub centre: Vec2,
    pub half: Vec2,
    pub yaw: f32,
    pub tint: u8,
    /// Has the usual things standing round it.
    pub yard: bool,
    /// Which modelled house it is, if it is one that can be gone into.
    pub kind: Option<Kind>,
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
            building: self.kind,
            look: Look::House,
            centre: Vec3::new(self.centre.x, (top + bottom) * 0.5, self.centre.y),
            half: Vec3::new(self.half.x, (top - bottom) * 0.5, self.half.y),
            yaw: self.yaw,
            tint: self.tint,
        };
        // A modelled house is hollow: what is solid is its walls, its furniture and what is overhead.
        let inside = homes::furnished(&house).map(|(kind, layout)| layout.pieces.into_iter().map(move |piece| (kind, piece))).into_iter().flatten();
        let pieces: Vec<_> = inside.map(|(kind, piece)| Obstacle { building: None, look: piece.look, centre: homes::from_model(&house, kind, piece.centre), half: piece.half, yaw: self.yaw, tint: 0 }).collect();
        std::iter::once(house).chain(pieces).chain(plot.boxes()).collect()
    }
}

pub struct Lots {
    pub(super) houses: Vec<House>,
    /// What some of them are called, by where they stand.
    pub(super) names: Vec<(Vec2, &'static str)>,
    /// All the ground that is spoken for: centre, radius.
    pub(super) taken: Vec<(Vec2, f32)>,
}

impl Lots {
    /// Work out how each house's ground is to be dug.
    pub fn plots(&self, world: &World) -> Vec<Plot> {
        let called = |at: Vec2| self.names.iter().find(|n| n.0 == at).map_or("", |n| n.1);
        self.houses.iter().map(|h| Plot { name: called(h.centre), ..Plot::new(world, h.centre, h.half, h.yaw, h.kind) }).collect()
    }
}

/// Houses line the streets of Saltgrass, doors to the road.
pub fn lots(world: &World) -> Lots {
    // What already has its ground: the depot.
    let mut taken: Vec<(Vec2, f32)> = vec![(Vec2::new(2583.0, 2366.0), 9.0)];
    let mut houses = Vec::new();
    // The big house has the best place on the road, and had it first.
    let big = streets(world).first().and_then(|street| big_lot(street));
    taken.extend(big.map(|h| (h.centre, h.half.length())));
    // Saltgrass is set out house by house.
    let mut names = Vec::new();
    let modelled = saltgrass::lots().len();
    for (n, lot) in saltgrass::lots().into_iter().chain(super::lamp::lots()).chain(super::moor::lots()).enumerate() {
        let Some(street) = world.roads.iter().find(|r| r.name == lot.street) else { continue };
        let Some(leg) = street.pts.windows(2).min_by(|a, b| lot.off(a[0].xz()).total_cmp(&lot.off(b[0].xz()))) else { continue };
        let (a, b) = (leg[0].xz(), leg[1].xz());
        let out = lot.out((b - a).normalize());
        let pick = |salt: u32| world.scatter(lot.along as i32, lot.number as i32, salt);
        // Saltgrass has board houses and the garrison's huts, modelled inside and out.
        let kind = (n < modelled).then(|| match lot.name {
            saltgrass::STORE => Kind::Store,
            "Tin House" | "Barrel House" | "Limpet House" => Kind::Quonset,
            _ if pick(71) < 0.28 => Kind::Quonset,
            _ => Kind::Gable,
        });
        let half = kind.map_or(Vec2::new(3.0 + pick(72) * 0.9, 2.6 + pick(73) * 0.7), |k| k.layout().half());
        // No two of them stand quite in line.
        let centre = a + out * (street.half_width + 3.0 + pick(76) * 1.6 + half.y);
        taken.push((centre, half.length()));
        names.push((centre, lot.name));
        let yaw = (-out.x).atan2(-out.y) + (pick(74) - 0.5) * 0.16;
        houses.push(House { centre, half, yaw, tint: lot.number % 6, yard: true, kind });
    }
    houses.extend(big);
    Lots { houses, names, taken }
}

/// Across the road from the depot yard, door to the road like the rest.
fn big_lot(street: &Road) -> Option<House> {
    const HALF: Vec2 = Vec2::new(5.2, 3.8);
    let over = super::START + Vec2::new(-1.5, 38.0);
    let near = |p: &Vec3| p.xz().distance(over);
    let k = (1..street.pts.len()).min_by(|&a, &b| near(&street.pts[a]).total_cmp(&near(&street.pts[b])))?;
    let (a, b) = (street.pts[k - 1].xz(), street.pts[k].xz());
    let along = (b - a).normalize();
    let out = along.perp() * along.perp().dot(over - b).signum();
    let centre = b + along * (over - b).dot(along) + out * (street.half_width + 3.2 + HALF.y);
    // Nowhere near the depot on an island laid out some other way.
    (centre.distance(over) < 12.0).then_some(House { centre, half: HALF, yaw: (-out.x).atan2(-out.y), tint: 2, yard: false, kind: None })
}
