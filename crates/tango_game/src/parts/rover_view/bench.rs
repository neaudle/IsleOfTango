// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Orthographic workbench. Rasterize the driving meshes into the pixel display
//! and keep the frontmost slot at each pixel for picking, even on a headless desk.
use super::{body, crane, fittings, jets, ItemKind, Slot};
use crate::overlay::{Ink, Sheet};
use bevy::prelude::*;
use tango_core::{arm::ArmSpec, rover::RoverSpec};

const N: usize = 172;
const ORIGIN: IVec2 = IVec2::new(8, 30);

pub(crate) struct View {
    pixels: Vec<Ink>,
    ids: Vec<Option<Slot>>,
    mounts: Vec<(Slot, IVec2)>,
}

impl View {
    pub fn new(parts: &[(Slot, ItemKind)], arm: &ArmSpec, angle: i32, fitting: Option<ItemKind>) -> Self {
        use Slot::*;
        let spec = RoverSpec::fitted(parts.iter().copied());
        let at = |slot| parts.iter().find(|(s, _)| *s == slot).map(|(_, k)| *k);
        let mut pieces = Vec::new();
        let mut bounds = Vec::new();
        let mut mounts = Vec::new();
        let mut add = |slot, mesh: crane::Casting, pose: Transform| {
            pieces.push((slot, mesh, pose));
        };
        add(None, body::bare(&spec), Transform::IDENTITY);
        crane::assemble(Transform::from_translation(arm.base), Some(arm), |parent, mesh, joint, mut local| {
            if matches!(joint, Some(crane::Joint::Boom)) {
                local.rotation = Quat::from_rotation_x(0.65);
            }
            let pose = parent * local;
            add(None, mesh, pose);
            if matches!(joint, Some(crane::Joint::Jaw(side)) if side > 0.) && let Some(hat) = at(Hat) {
                add(None, fittings::worn(hat), pose);
            }
            pose
        });
        add(None, fittings::stays(&spec), Transform::IDENTITY);
        for (mesh, piece) in body::fitted_gear(&spec, at) {
            use body::Piece;
            let (Piece::Wheel(i) | Piece::Link(i) | Piece::Coil(i)) = piece else { continue };
            let slot = Wheel(i as u8);
            let hub = spec.place(slot, ItemKind::RoadWheel).0;
            let inside = hub - Vec3::X * hub.x.signum() * (spec.wheels[i].half() + 0.006);
            match piece {
                Piece::Wheel(_) => {
                    mounts.push((slot, hub));
                    add(Some(slot), mesh, Transform::from_translation(hub));
                }
                Piece::Link(_) => add(None, mesh, body::between(body::pivot(&spec, i), inside)),
                _ => {
                    let top = Vec3::new(hub.x.signum() * (spec.body_half.x + 0.006), spec.body_half.y * 0.36, hub.z);
                    add(None, mesh, body::between(top, inside));
                }
            }
        }
        for slot in [Bed, Frame, Motor, Left, Right, Tail] {
            // Keep all potential pontoons or pipes in frame, so moving
            // between a flank and the tail doesn't move the target away.
            if let Some(k) = fitting.filter(|k| k.slots().contains(&slot)) {
                let (p, r) = spec.place(slot, k);
                if matches!(slot, Left | Right | Tail) {
                    let half = k.build().0;
                    for sign in [-1., 1.] {
                        bounds.push(p + r * Vec3::Z * sign * half.z);
                    }
                }
                if at(slot).is_none() {
                    mounts.push((slot, p));
                }
            }
            let Some(kind) = at(slot) else { continue };
            let (mut p, r) = spec.place(slot, kind);
            if slot == Motor {
                p = Vec3::new(0., -0.04, spec.tail() + 0.055);
            }
            mounts.push((slot, p));
            let pose = Transform::from_translation(p).with_rotation(r);
            match slot {
                Bed => add(Some(slot), fittings::flatbed(spec.links == 0), pose),
                Frame => add(Some(slot), fittings::frame(true), Transform::from_translation(p.with_y(0.))),
                Motor => {
                    add(Some(slot), fittings::tail(Some(kind), &spec), Transform::IDENTITY);
                    if kind == ItemKind::StockMotor && spec.has_bed() {
                        // Slide the recessed motor partway out of its socket for service.
                        add(Some(slot), fittings::motor(kind), pose);
                    } else if kind == ItemKind::Clockwork {
                        add(Some(slot), fittings::key(), fittings::turned(spec.tail(), 0., 1.));
                    }
                }
                _ => add(Some(slot), if kind == ItemKind::Float { fittings::float(340.) } else { jets::lying() }, pose),
            }
        }
        let rotation = Quat::from_rotation_x(0.93)*Quat::from_rotation_y((angle as f32+1.)*std::f32::consts::FRAC_PI_8);
        let rotate = |p| rotation * p * Vec3::new(1., -1., 1.);
        let mut lo = Vec2::splat(f32::INFINITY);
        let mut hi = -lo;
        let mut include = |v: Vec2| {
            lo = lo.min(v);
            hi = hi.max(v);
        };
        for (_, mesh, pose) in &mut pieces {
            for p in &mut mesh.points {
                let v = rotate(pose.transform_point(Vec3::from(*p)));
                include(v.truncate());
                *p = v.to_array();
            }
        }
        for p in bounds.into_iter().chain(mounts.iter().map(|&(_, p)| p)) {
            include(rotate(p).truncate());
        }
        let scale = (N-18) as f32/(hi-lo).max_element();
        let project = |v: Vec3| ((v.truncate()-(lo+hi)*0.5)*scale+Vec2::splat(N as f32*0.5)).extend(v.z);
        let mounts = mounts.into_iter().map(|(s, p)| (s, ORIGIN+project(rotate(p)).truncate().round().as_ivec2())).collect();
        let mut view = Self { pixels: vec![[0; 4]; N*N], ids: vec![None; N*N], mounts };
        let mut depth = vec![f32::NEG_INFINITY; N*N];
        for (slot, mesh, _) in pieces {
            for (tri, color) in mesh.points.chunks_exact(3).zip(mesh.colors.iter().step_by(3)) {
                let face = [0, 1, 2].map(|i| project(tri[i].into()));
                view.triangle(&mut depth, slot, face, *color, scale);
            }
        }
        view
    }

    fn triangle(&mut self, depth: &mut [f32], slot: Option<Slot>, [a, b, c]: [Vec3;3], color: [f32;4], scale: f32) {
        let u = (b-a).truncate();
        let v = (c-a).truncate();
        let det = u.perp_dot(v);
        // Screen Y points down. Skip back faces and edge-on triangles.
        if det >= -0.001 { return }
        let min = a.min(b).min(c).as_uvec3();
        let max = a.max(b).max(c).as_uvec3();
        let normal = u.extend((b.z-a.z)*scale).cross(v.extend((c.z-a.z)*scale)).normalize();
        let light = 0.48 + normal.dot(Vec3::new(0.45, 0.75, -0.48)).max(0.)*0.8;
        let ink = Srgba::from(LinearRgba::rgb(color[0]*light, color[1]*light, color[2]*light)).to_u8_array();
        for y in min.y..=max.y {
            for x in min.x..=max.x {
                let q = Vec2::new(x as f32+0.5, y as f32+0.5) - a.truncate();
                let (i, j) = (q.perp_dot(v)/det, u.perp_dot(q)/det);
                if i < 0. || j < 0. || i+j > 1. { continue }
                let z = a.z + i*(b.z-a.z) + j*(c.z-a.z);
                let k = y as usize*N + x as usize;
                if z > depth[k] {
                    depth[k] = z;
                    self.ids[k] = slot;
                    self.pixels[k] = ink;
                }
            }
        }
    }

    pub fn point(&self, slot: Slot) -> IVec2 {
        self.mounts.iter().find(|(s, _)| *s == slot).map_or(ORIGIN+IVec2::splat(86), |&(_, p)|p)
    }

    pub fn pick(&self, pos: IVec2) -> Option<Slot> {
        let p = (pos-ORIGIN).as_uvec2();
        if p.max_element() >= N as u32 { return None }
        self.ids[p.y as usize*N+p.x as usize]
    }

    pub fn draw(&self, sheet: &mut Sheet, active: impl Fn(Slot) -> bool, tint: Ink) {
        for (i, &ink) in self.pixels.iter().enumerate() {
            let (x, y) = (i%N, i/N);
            let pos = ORIGIN.as_uvec2()+UVec2::new(x as u32, y as u32);
            let pixel = &mut sheet.dots[pos.y as usize*sheet.wide+pos.x as usize];
            if self.ids[i].is_some_and(&active) {
                let edge = [i-1, i+1, i-N, i+N].iter().any(|&j|self.ids[i]!=self.ids[j]);
                *pixel = if edge { tint } else {
                    std::array::from_fn(|j| ((ink[j] as u16*2 + tint[j] as u16)/3) as u8)
                };
            } else if ink[3]!=0 { *pixel = ink; }
            else if x%16 == 6 && y%16 == 6 { *pixel = [63, 88, 89, 255]; }
        }
    }
}
