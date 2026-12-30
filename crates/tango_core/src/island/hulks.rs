// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Old carriers from when the island was a supply base, each where it last
//! stopped. Their cells still hold a charge. The first is on a hilltop by the
//! village, where only its pennant shows from the road. The rest are further
//! off and harder to get to and home from, and are left to be noticed: each can
//! be seen from a road. There are just enough for every lamp and the rover's two.

use super::*;

/// Where one stands, which way its nose points, and the cells beside it.
struct Hulk {
    at: Vec2,
    yaw: f32,
    cells: &'static [&'static str],
}

const fn hulk(x: f32, z: f32, yaw: f32, cells: &'static [&'static str]) -> Hulk {
    Hulk { at: Vec2::new(x, z), yaw, cells }
}

const HULKS: [Hulk; 11] = [
    hulk(2816.0, 2408.0, 0.5, &["cell-a"]),
    hulk(2801.0, 2296.0, 1.9, &["cell-b"]),
    hulk(2984.0, 2349.0, 2.6, &["cell-c", "cell-d"]),
    hulk(2109.0, 2817.0, 0.2, &["cell-e"]),
    hulk(2161.0, 2601.0, 1.2, &["cell-f"]),
    hulk(3105.0, 3017.0, 0.9, &["cell-g", "cell-h"]),
    hulk(2824.0, 1744.0, 2.2, &["cell-i"]),
    hulk(2928.0, 1493.0, 0.7, &["cell-j", "cell-k"]),
    hulk(2919.0, 1008.0, 2.9, &["cell-l", "cell-m"]),
    hulk(2860.0, 1840.0, 1.4, &["cell-n"]),
    hulk(2295.0, 1591.0, 0.3, &["cell-o", "cell-p"]),
];
/// Half the size of one, m.
pub(super) const HALF: Vec3 = Vec3::new(0.55, 0.36, 1.15);

impl Hulk {
    /// From its own frame to the island: `x` out of the side with the hatch.
    fn out(&self, x: f32, z: f32) -> Vec2 {
        let (s, c) = self.yaw.sin_cos();
        self.at + Vec2::new(c * x + s * z, -s * x + c * z)
    }
}

/// The hulks themselves, and the first one's pennant.
pub(super) fn things() -> impl Iterator<Item = (Look, Vec2, Vec3, f32, u8)> {
    let first = &HULKS[0];
    let whip = (Look::Pennant, first.out(-0.3, HALF.z + 0.3), Vec3::new(0.02, 1.7, 0.02), first.yaw, 0);
    HULKS.iter().enumerate().map(|(k, h)| (Look::Hulk, h.at, HALF, h.yaw, k as u8)).chain([whip])
}

/// The cells that have come out of them, clear enough of the side to be driven up to.
pub(super) fn cells(world: &World) -> Vec<Item> {
    let one = |h: &Hulk, k: usize, tag| {
        let at = h.out(HALF.x + 1.4, k as f32 * 0.55 - 0.2);
        on(world, ItemKind::Cell, at.x, at.y, h.yaw + 0.5 + k as f32).tagged(tag)
    };
    HULKS.iter().flat_map(|h| h.cells.iter().enumerate().map(move |(k, tag)| one(h, k, *tag))).collect()
}
