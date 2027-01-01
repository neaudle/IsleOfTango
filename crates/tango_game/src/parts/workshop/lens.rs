// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the workshop's camera is, and everything that goes by it: the way from the picture to the
//! rover and back, and the shelf along the foot of it. Places on the picture go from -1 to 1,
//! right and up. Nothing here needs a window.

use crate::speech::ROOM;
use bevy::prelude::*;
use tango_core::cargo::ItemKind;
use tango_core::rover::RoverSpec;

/// Half the height of the view, as a tangent.
const TAN: f32 = 0.36;
/// How far up the picture the middle of the rover is, clear of the shelf.
const RAISED: f32 = 0.26;
/// The shelf, in dots from the foot of the picture, and the widest one place on it gets.
pub const SHELF: f32 = 74.;
pub const CELL: f32 = 42.;
/// What is under the parts on it: how many there are, and then the keys.
const UNDER: f32 = 27.;

pub struct Lens {
    pub glass: Vec2,
    /// Round, and down from level.
    turn: Vec2,
    zoom: f32,
    /// Where those have got to, and the middle and reach of the rover.
    now: (Vec2, f32, f32, f32),
}

impl Lens {
    pub fn new(glass: Vec2, spec: &RoverSpec) -> Self {
        let (turn, zoom) = (Vec2::new(0.62, 0.52), 1.);
        let (middle, reach) = measure(spec);
        Self { glass, turn, zoom, now: (turn, zoom, middle, reach) }
    }

    pub fn orbit(&mut self, by: Vec2) {
        self.turn.x += by.x;
        self.turn.y = (self.turn.y + by.y).clamp(-0.12, 1.5);
    }

    pub fn nearer(&mut self, by: f32) {
        self.zoom = (self.zoom * (-0.1 * by).exp()).clamp(0.6, 1.5);
    }

    /// `beyond` is anywhere off the end of the rover that has to be seen as well.
    pub fn follow(&mut self, spec: &RoverSpec, beyond: impl Iterator<Item = Vec3>, dt: f32) {
        let k = 1. - (-dt * 16.).exp();
        let (middle, reach) = measure(spec);
        let reach = beyond.map(|p| (p.z - middle).abs() + 0.2).fold(reach, f32::max);
        self.now.0 = self.now.0.lerp(self.turn, k);
        self.now.1 += (self.zoom - self.now.1) * k;
        self.now.2 += (middle - self.now.2) * k * 0.5;
        self.now.3 += (reach - self.now.3) * k * 0.5;
    }

    fn distance(&self) -> f32 { self.now.3 * 1.5 / TAN * self.now.1 }

    /// In front of this there is nothing but what the workshop puts there.
    fn near(&self) -> f32 { (self.distance() - self.now.3 - 0.3).max(0.25) }

    /// How far in front of the camera the shelf is, m.
    pub fn depth(&self) -> f32 { self.near() + 0.12 }

    fn aspect(&self) -> f32 { self.glass.x / self.glass.y }

    /// In the rover's frame.
    pub fn eye(&self) -> Transform {
        let (turn, _, middle, _) = self.now;
        let rotation = (Quat::from_rotation_x(turn.y) * Quat::from_rotation_y(-turn.x)).inverse();
        let d = self.distance();
        Transform::from_translation(Vec3::new(0., 0.05, middle) + rotation * Vec3::new(0., -RAISED * TAN * d, d)).with_rotation(rotation)
    }

    pub fn camera(&self) -> (Transform, f32, f32) {
        (self.eye(), 2. * TAN.atan(), self.near())
    }

    /// From the rover's frame to the camera's.
    pub fn local(&self, at: Transform) -> Transform {
        let eye = self.eye();
        let back = eye.rotation.inverse();
        Transform { translation: back * (at.translation - eye.translation), rotation: back * at.rotation, scale: at.scale }
    }

    /// Where something of the rover's is on the picture.
    pub fn see(&self, at: Vec3) -> Vec2 {
        let p = self.local(Transform::from_translation(at)).translation;
        p.truncate() / (-p.z).max(0.01) / Vec2::new(TAN * self.aspect(), TAN)
    }

    /// The line of sight through there, in the rover's frame.
    pub fn sight(&self, at: Vec2) -> (Vec3, Vec3) {
        let eye = self.eye();
        (eye.translation, (eye.rotation * self.out(at, 1.)).normalize())
    }

    fn out(&self, at: Vec2, depth: f32) -> Vec3 {
        (at * Vec2::new(TAN * self.aspect(), TAN)).extend(-1.) * depth
    }

    /// As big as it is on the rover, but this side of it.
    pub fn in_hand(&self, at: Vec2, turn: Quat) -> Transform {
        let depth = self.distance() - self.now.3 * 0.75;
        Transform::from_translation(self.out(at, depth)).with_rotation(self.eye().rotation.inverse() * turn).with_scale(Vec3::splat(depth / self.distance()))
    }

    /// Screen pixels to a dot of the glass.
    pub fn dot(&self) -> f32 { (self.glass / ROOM).min_element().floor().max(1.) }

    pub fn dots(&self) -> Vec2 { (self.glass / self.dot()).ceil() }

    pub fn from_dots(&self, at: Vec2) -> Vec2 {
        (at * self.dot() / self.glass * 2. - 1.) * Vec2::new(1., -1.)
    }

    pub fn to_dots(&self, at: Vec2) -> Vec2 {
        (at * Vec2::new(1., -1.) + 1.) * 0.5 * self.glass / self.dot()
    }

    pub fn over_shelf(&self, at: Vec2) -> bool { self.to_dots(at).y > self.dots().y - SHELF }

    /// How wide a place on the shelf is, and where the first begins, in dots.
    pub fn cells(&self, count: usize) -> (f32, f32) {
        let wide = CELL.min((self.dots().x - 12.) / count.max(1) as f32);
        (wide, (self.dots().x - wide * count as f32) * 0.5)
    }

    pub fn cell_at(&self, n: usize, count: usize) -> Vec2 {
        let (wide, left) = self.cells(count);
        self.from_dots(Vec2::new(left + wide * (n as f32 + 0.5), self.dots().y - (SHELF + UNDER) * 0.5))
    }

    pub fn cell_under(&self, at: Vec2, count: usize) -> Option<usize> {
        let (wide, left) = self.cells(count);
        let n = ((self.to_dots(at).x - left) / wide).floor();
        (self.over_shelf(at) && n >= 0. && n < count as f32).then_some(n as usize)
    }

    /// The size of a dot at the shelf, m.
    pub fn at_shelf(&self) -> f32 { 2. * TAN * self.depth() * self.dot() / self.glass.y }

    /// How a part sits in its place on the shelf.
    pub fn cell(&self, n: usize, count: usize, kind: ItemKind) -> Transform {
        let half = kind.build().0;
        // Wheels stand up. They lie on their backs otherwise, and all look like lids.
        let up = if kind.is_wheel() { Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2) } else { Quat::IDENTITY };
        let turn = Quat::from_rotation_x(0.5) * Quat::from_rotation_y(if kind.is_wheel() { -0.9 } else { 0.7 }) * up;
        // As large as will go in, seen from there.
        let m = Mat3::from_quat(turn);
        let wide = m.x_axis.x.abs() * half.x + m.y_axis.x.abs() * half.y + m.z_axis.x.abs() * half.z;
        let tall = m.x_axis.y.abs() * half.x + m.y_axis.y.abs() * half.y + m.z_axis.y.abs() * half.z;
        let (cell, _) = self.cells(count);
        let room = Vec2::new(cell - 4., SHELF - UNDER - 9.) * 0.5 * self.at_shelf();
        let scale = (room.x / wide).min(room.y / tall);
        Transform::from_translation(self.out(self.cell_at(n, count), self.depth())).with_rotation(turn).with_scale(Vec3::splat(scale))
    }

    /// From the foot of the picture to the top of the shelf, for the board behind it: its middle and its size.
    pub fn board(&self) -> (Vec3, Vec2) {
        let dots = self.dots();
        let depth = self.depth() + 0.09;
        let size = Vec2::new(dots.x + 8., SHELF + 8.) * self.at_shelf() * depth / self.depth();
        let at = self.from_dots(Vec2::new(dots.x * 0.5, dots.y - SHELF * 0.5 + 4.));
        (self.out(at, depth), size)
    }
}

/// The middle of a rover, along it, and how far it goes each way from there.
fn measure(spec: &RoverSpec) -> (f32, f32) {
    (spec.body_offset.z, spec.body_half.z + 0.24)
}
