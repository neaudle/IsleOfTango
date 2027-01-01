// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What colour the ground is, for the terrain, the plants on it and anything
//! else drawn to match. `soil.wgsl` adds what is too fine for a mesh.

use super::{Ground, Surface, World};
use crate::noise::{fbm, mix, noise, smoothstep};
use glam::Vec2;

impl World {
    /// Ground colour in sRGB for the terrain mesh.
    pub fn colour(&self, x: f32, z: f32, g: &Ground) -> [f32; 3] {
        let blend = |a: [f32; 3], b: [f32; 3], t: f32| [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)];
        let off = || match g.stone {
            0.0 => self.planted(x, z, g),
            stone => blend(self.planted(x, z, g), self.surface_colour(x, z, g, Surface::Rock), stone),
        };
        // Off the roads what is there and what is beside it are one thing.
        if g.paved >= 1.0 && g.surface == g.beside {
            return off();
        }
        let on = self.surface_colour(x, z, g, g.surface);
        if g.paved >= 1.0 { on } else { blend(off(), on, g.paved) }
    }

    /// How freely the wild mats of the tundra grow: thick on the heath, thin
    /// in long grass, less where people mow and tread, and not at all where
    /// there is no turf.
    pub fn mats(&self, x: f32, z: f32, g: &Ground) -> f32 {
        if !matches!(g.beside, Surface::Grass | Surface::Rock) || g.beside == Surface::Rock && g.height < 0.5 || self.crust(x, z).abs() > 0.3 {
            return 0.0;
        }
        let here = self.habitat(x, z);
        let wild = 0.2 + 0.8 * here.heath.max(0.6 * here.fell);
        wild * (1.0 - 0.8 * here.wood) * if self.settled(Vec2::new(x, z)) { 0.35 } else { 1.0 }
    }

    /// The land with what grows on it. Nothing on a tundra is one plant for
    /// long: mats of dark crowberry, rusty bilberry on the drier rises and
    /// pale lichen between. `soil.wgsl` does the same sum at every pixel.
    fn planted(&self, x: f32, z: f32, g: &Ground) -> [f32; 3] {
        let mut c = self.under(x, z, g);
        let own = self.mats(x, z, g);
        if own == 0.0 {
            return c;
        }
        let mat = fbm(x / 9.0, z / 9.0, 3, self.seed ^ 62) + 0.3 * noise(x / 61.0, z / 61.0, self.seed ^ 53);
        let rust = fbm(x / 21.0, z / 21.0, 3, self.seed ^ 63) + 0.2 * smoothstep(40.0, 230.0, g.height);
        let shares = [smoothstep(0.16, 0.52, -mat) * 0.4, smoothstep(0.08, 0.46, rust) * 0.45, smoothstep(0.03, 0.36, mat) * 0.6];
        for (tone, share) in [[0.53, 0.52, 0.37], [0.44, 0.325, 0.185], [0.24, 0.25, 0.135]].iter().zip(shares) {
            c = std::array::from_fn(|i| mix(c[i], tone[i], share * own));
        }
        c
    }

    /// The colour of the land with its mats, its roads and its bare rock
    /// taken off: `soil.wgsl` lays those over it itself, sharp at any distance.
    pub fn under(&self, x: f32, z: f32, g: &Ground) -> [f32; 3] {
        let ground = match g.beside {
            Surface::Rock if g.height < 0.5 => Surface::Sand,
            Surface::Rock => Surface::Grass,
            other => other,
        };
        let c = self.surface_colour(x, z, g, ground);
        let crust = self.crust(x, z);
        if crust == 0.0 {
            return c;
        }
        let tone = if crust > 0.0 {
            // So dark that `soil.wgsl` knows the rock on it for lava. Where
            // there is a pocket of soil there is moss.
            let moss = 1.0 - smoothstep(0.25, 0.6, g.stone);
            [mix(0.095, 0.36, moss), mix(0.093, 0.385, moss), mix(0.1, 0.2, moss)]
        } else {
            // Rust red where the fire was hottest, and black lower down.
            let hot = (0.35 + 0.35 * fbm(x / 34.0, z / 34.0, 3, self.seed ^ 38) + 0.011 * (g.height - 75.0)).clamp(0.0, 1.0);
            [mix(0.19, 0.36, hot), mix(0.165, 0.205, hot), mix(0.16, 0.155, hot)]
        };
        let share = smoothstep(0.1, 0.6, crust.abs());
        std::array::from_fn(|i| mix(c[i], tone[i], share))
    }

    fn surface_colour(&self, x: f32, z: f32, g: &Ground, surface: Surface) -> [f32; 3] {
        let s = self.seed;
        let n1 = noise(x / 37.0, z / 37.0, s ^ 51);
        let n2 = noise(x / 5.3, z / 5.3, s ^ 52);
        // Fine grain you only see from the rover's height.
        let grain = noise(x / 0.55, z / 0.55, s ^ 54);
        let speck = noise(x / 0.23, z / 0.23, s ^ 55);
        if matches!(surface, Surface::Dirt | Surface::Mud) {
            if let Some((_, depth)) = crate::island::wheel_marks(x, z) {
                let v = 0.34 + 0.045 * grain - 2.5 * depth;
                return [v, v * 0.78, v * 0.54];
            }
            let soot = crate::island::scorch(x, z);
            if soot > 0.0 {
                let v = 0.30 - 0.21 * soot + 0.045 * grain;
                return [v, v * 0.87, v * 0.8];
            }
        }
        let c = match surface {
            Surface::Asphalt => {
                let patch = smoothstep(0.1, 0.4, fbm(x / 17.0, z / 17.0, 2, s ^ 43));
                // Old tar seams wander across the worn patches.
                let seam = 1.0 - smoothstep(0.0, 0.035, noise(x / 3.1, z / 3.1, s ^ 56).abs());
                let v = 0.2 + 0.07 * patch + 0.02 * n2 + 0.018 * speck - 0.07 * seam * patch;
                [v, v, v + 0.012]
            }
            Surface::Gravel => {
                let v = 0.07 * speck + 0.04 * grain + 0.03 * n2;
                // Rolled stones are pale with dust, loose ones dark between.
                let v = v + 0.05 * g.tread;
                [0.5 + v, 0.47 + v, 0.42 + v * 0.8]
            }
            Surface::Dirt => {
                let v = 0.05 * grain + 0.03 * speck + 0.03 * n2;
                [0.37 + v, 0.29 + v * 0.8, 0.2 + v * 0.5]
            }
            Surface::Mud => {
                // Peaty bog: dark where water stands, sedge green at the tussocks.
                let pool = smoothstep(-0.1, 0.5, noise(x / 2.3, z / 2.3, s ^ 57));
                [mix(0.33, 0.2, pool) + 0.03 * grain, mix(0.36, 0.17, pool) + 0.03 * grain, mix(0.19, 0.12, pool)]
            }
            Surface::Sand => {
                let wet = 1.0 - smoothstep(0.2, 1.6, g.height - self.fresh(x, z).unwrap_or(0.0));
                // (`soil.wgsl` lays on the foam, wherever the sea has got to.)
                let v = 0.23 - 0.07 * wet + 0.02 * n2 + 0.03 * speck;
                [v, v - 0.005, v + 0.01]
            }
            Surface::Rock => {
                let v = mix(0.28, 0.12, smoothstep(0.1, 0.6, self.crust(x, z))) + 0.05 * n1 + 0.04 * n2 + 0.04 * grain;
                [v + 0.025, v + 0.005, v - 0.02]
            }
            Surface::Snow => [0.93, 0.95, 0.97],
            // Sand still, as far down as the sea ever goes, and then the deep.
            Surface::Water => {
                let deep = smoothstep(-1.5, -6.0, g.height - self.fresh(x, z).unwrap_or(0.0));
                let v = 0.16 + 0.02 * n2 + 0.03 * speck;
                [mix(v, 0.13, deep), mix(v - 0.005, 0.2, deep), mix(v + 0.01, 0.22, deep)]
            }
            Surface::Deck => [0.33, 0.36, 0.37],
            Surface::Grass => {
                // Straw-green tundra, and over it whatever does best here.
                let here = self.habitat(x, z);
                let scree = smoothstep(250.0, 390.0, g.height + n1 * 50.0);
                let mut c = [0.44, 0.44, 0.215];
                for (tone, share) in [
                    ([0.375, 0.325, 0.185], 0.75 * here.heath),
                    ([0.305, 0.375, 0.16], 0.9 * here.meadow),
                    // Rusty sedge runs out from the edge of a bog.
                    ([0.43, 0.335, 0.15], 0.75 * smoothstep(0.0, 0.5, here.bog)),
                    ([0.47, 0.445, 0.33], 0.85 * here.fell),
                    ([0.41, 0.38, 0.34], scree),
                    // Needles, moss and shade.
                    ([0.27, 0.25, 0.145], 0.8 * here.wood),
                ] {
                    c = std::array::from_fn(|i| mix(c[i], tone[i], share));
                }
                for v in &mut c {
                    *v += 0.03 * n1 + 0.03 * n2 + 0.03 * grain + 0.02 * speck;
                }
                // Tussocks: darker clumps with a lighter, drier crown.
                let clump = smoothstep(0.25, 0.6, noise(x / 1.4, z / 1.4, s ^ 41));
                c[0] -= 0.05 * clump;
                c[1] -= 0.035 * clump;
                c[2] -= 0.04 * clump;
                c
            }
        };
        c
    }
}
