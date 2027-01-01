// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Fit the main camera to the rover. Keep just the frontmost slot at each
//! instrument pixel for picking and the selection outline, also on a headless desk.
use super::{body, casting::Casting, crane, fittings, ItemKind, Slot};
use crate::overlay::{Ink, Sheet};
use bevy::prelude::*;
use tango_core::{arm::Arm, rover::RoverSpec};

const FOCAL: f32 = 380.;
const N: usize = 172;
const ORIGIN: IVec2 = IVec2::new(8, 30);

pub(crate) struct View {
    pub parts: Vec<(Slot, ItemKind)>,
    pub spec: RoverSpec,
    pub arm: Arm,
    eye: Transform,
    centre: Vec2,
    near: f32,
    ids: Vec<Option<Slot>>,
    mounts: Vec<(Slot, IVec2)>,
}

impl View {
    pub fn new(parts: Vec<(Slot, ItemKind)>, mut arm: Arm, ride: tango_core::rover::Ride, angle: Vec2, fitting: Option<ItemKind>, sheet_centre: Vec2) -> Self {
        use Slot::*;
        let spec = RoverSpec::fitted_at(parts.iter().copied(), ride);
        let at = |slot| parts.iter().find(|(s, _)| *s == slot).map(|(_, k)| *k);
        let mut pieces = Vec::new();
        let mut bounds = Vec::new();
        let mut mounts = Vec::new();
        let mut add = |slot, mesh: Casting, pose: Transform| {
            pieces.push((slot, mesh, pose));
        };
        add(None, body::bare(&spec), Transform::IDENTITY);
        arm.swing = 0.;
        arm.wrist = 0.;
        arm.bow = [0.; 2];
        arm.len = arm.spec.min_len;
        arm.elev = 0.65;
        arm.gaze = 0.;
        crane::assemble(Transform::from_translation(arm.spec.base), &arm.spec, |parent, mesh, joint| {
            let pose = parent * joint.as_ref().map_or(Transform::IDENTITY, |j| j.pose(&arm));
            add(None, mesh, pose);
            if matches!(joint, Some(crane::Joint::Jaw(side)) if side > 0.) && let Some(hat) = at(Hat) {
                add(None, fittings::worn(hat), pose);
            }
            pose
        });
        add(None, fittings::stays(&spec), Transform::IDENTITY);
        for (mesh, piece) in body::fitted_gear(&spec, at) {
            use body::Piece;
            let pose = piece.service(&spec);
            let slot = if let Piece::Wheel(i) = piece {
                let slot = Wheel(i as u8);
                mounts.push((slot, pose.translation));
                Some(slot)
            } else if let Piece::Twin(i) = piece {
                let slot = Twin(i as u8);
                mounts.push((slot, pose.translation));
                Some(slot)
            } else { None };
            add(slot, mesh, pose);
        }
        for i in [2, 3] {
            if let Some(k) = fitting.filter(|k| k.slots().contains(&Twin(i)))
                && at(Twin(i)).is_none() {
                mounts.push((Twin(i), spec.place(Twin(i), k).0));
            }
        }
        for slot in [Bed, Frame, Motor, Left, Right, Tail, WingLeft, WingRight, HighLeft, HighRight] {
            if slot.on_extension() && spec.links == 0 { continue; }
            // Keep all potential pontoons or pipes in frame, so moving
            // between a flank and the tail doesn't move the target away.
            if let Some(k) = fitting.filter(|k| k.slots().contains(&slot)) {
                let (mut p, r) = spec.place(slot, k);
                if slot == Motor { p = fittings::service_point(&spec); }
                if matches!(slot, Left | Right | Tail | WingLeft | WingRight | HighLeft | HighRight) {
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
                p = fittings::service_point(&spec);
            }
            mounts.push((slot, p));
            let pose = Transform::from_translation(p).with_rotation(r);
            match slot {
                Bed | Frame => add(Some(slot), fittings::deck(kind, Some(&spec)), pose),
                Motor => {
                    add(Some(slot), fittings::serviced(kind, &spec), Transform::IDENTITY);
                    if kind == ItemKind::Clockwork {
                        add(Some(slot), fittings::key(), body::Piece::Key.service(&spec));
                    }
                }
                _ => add(Some(slot), fittings::attachment(kind).expect("bolt-on part"), pose),
            }
        }
        // The tray is to the right. Fit the perspective silhouette about
        // the centre of the opening, accounting for parallax off-axis.
        let rotation = Quat::from_rotation_x(angle.y)*Quat::from_rotation_y(angle.x);
        let centre = ORIGIN.as_vec2() + Vec2::splat(N as f32 * 0.5);
        let offset = (centre - sheet_centre) * Vec2::new(1., -1.) / FOCAL;
        let mut lo = Vec2::splat(f32::INFINITY);
        let mut hi = -lo;
        let mut front = f32::NEG_INFINITY;
        let mut include = |v: Vec3| {
            let xy = v.truncate() + offset*v.z;
            lo = lo.min(xy);
            hi = hi.max(xy);
            front = front.max(v.z);
        };
        for (_, mesh, pose) in &mut pieces {
            for p in &mut mesh.points {
                let v = rotation * pose.transform_point(Vec3::from(*p));
                include(v);
                *p = v.to_array();
            }
        }
        for p in bounds.into_iter().chain(mounts.iter().map(|&(_, p)| p)) {
            include(rotation*p);
        }
        let near = (hi-lo).max_element()*FOCAL/(N-18) as f32;
        let distance = front + near;
        let camera = ((hi+lo)*0.5-offset*distance).extend(distance);
        let eye = Transform::from_translation(rotation.inverse()*camera).with_rotation(rotation.inverse());
        let project = |v: Vec3| {
            let inv = (distance-v.z).recip();
            let xy = ((v-camera).truncate()*inv-offset)*Vec2::new(FOCAL,-FOCAL);
            (xy+Vec2::splat(N as f32*0.5)).extend(inv)
        };
        let mounts = mounts.into_iter().map(|(s, p)| (s, ORIGIN+project(rotation*p).truncate().floor().as_ivec2())).collect();
        let mut view = Self { parts, spec, arm, eye, centre: sheet_centre, near: near - 0.12, ids: vec![None; N*N], mounts };
        let mut depth = vec![0.; N*N];
        for (slot, mesh, _) in pieces {
            for tri in mesh.points.chunks_exact(3) {
                view.triangle(&mut depth, slot, [0, 1, 2].map(|i| project(tri[i].into())));
            }
        }
        // A hub centre can project onto the bed when looking across
        // the rover. Put its handle on the visible tread in that case.
        // Entirely hidden mounts still have an accessible socket.
        for i in 0..view.mounts.len() {
            let (slot, centre) = view.mounts[i];
            if !matches!(slot, Wheel(_)) || view.pick(centre) == Some(slot) { continue; }
            let mut sum = IVec2::ZERO;
            let mut count = 0;
            for (j, id) in view.ids.iter().enumerate() {
                if *id == Some(slot) {
                    sum += IVec2::new((j%N) as i32, (j/N) as i32);
                    count += 1;
                }
            }
            if count > 0 {
                let handle = ORIGIN + sum/count;
                if view.pick(handle) == Some(slot) { view.mounts[i].1 = handle; }
            }
        }
        view
    }

    pub fn camera(&self, height: f32) -> (Transform, f32, f32) {
        (self.eye, 2.*(height/(2.*FOCAL)).atan(), self.near)
    }

    fn triangle(&mut self, depth: &mut [f32], slot: Option<Slot>, [a, b, c]: [Vec3;3]) {
        let u = (b-a).truncate();
        let v = (c-a).truncate();
        let det = u.perp_dot(v);
        // Screen Y points down. Skip back faces and edge-on triangles.
        if det >= -0.001 { return }
        let min = a.min(b).min(c).as_uvec3();
        let max = a.max(b).max(c).as_uvec3();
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
                }
            }
        }
    }

    pub fn drop_pose(&self, slot: Slot, kind: ItemKind) -> (Vec3, Quat) {
        let (mut p, r) = self.spec.place(slot, kind);
        if slot == Slot::Motor && kind == ItemKind::StockMotor && self.spec.has_bed() {
            p = fittings::service_point(&self.spec);
        }
        if let Slot::Wheel(i) = slot {
            p = body::Piece::Wheel(i as usize).service(&self.spec).translation;
        }
        (p, r)
    }

    /// Put the loose mesh on the cursor ray, between the lens and the nearest tread.
    pub fn in_hand(&self, pos: IVec2, rotation: Quat, kind: ItemKind) -> Transform {
        let xy = (pos.as_vec2() + Vec2::splat(0.5) - self.centre) * Vec2::new(1.,-1.) / FOCAL;
        let depth = self.near + 0.06;
        let scale = (depth*20./FOCAL).min(0.052) / kind.build().0.length();
        Transform::from_translation(self.eye.transform_point(xy.extend(-1.)*depth))
            .with_rotation(rotation).with_scale(Vec3::splat(scale))
    }

    pub fn near_mount(&self, p: IVec2) -> bool {
        self.mounts.iter().any(|(_,at)| at.distance_squared(p) <= 81)
    }

    pub fn point(&self, slot: Slot) -> IVec2 {
        self.mounts.iter().find(|(s, _)| *s == slot).map_or(ORIGIN+IVec2::splat(86), |&(_, p)|p)
    }

    pub fn pick(&self, pos: IVec2) -> Option<Slot> {
        let p = (pos-ORIGIN).as_uvec2();
        if p.max_element() >= N as u32 { return None }
        self.ids[p.y as usize*N+p.x as usize]
    }

    pub fn highlight(&self, sheet: &mut Sheet, active: impl Fn(Slot) -> bool, tint: Ink) {
        for (i, id) in self.ids.iter().enumerate() {
            let (x, y) = (i%N, i/N);
            let pos = ORIGIN.as_uvec2()+UVec2::new(x as u32, y as u32);
            let pixel = &mut sheet.dots[pos.y as usize*sheet.wide+pos.x as usize];
            if id.is_some_and(&active) {
                let edge = [i-1, i+1, i-N, i+N].iter().any(|&j|self.ids[i]!=self.ids[j]);
                *pixel = if edge { tint } else { [tint[0], tint[1], tint[2], 68] };
            }
        }
    }
}
