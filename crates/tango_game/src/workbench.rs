// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Working on the rover by hand while the spanners are out: point at a part
//! on it or lying near it, pick it up, and put it down where it goes, or on
//! the ground. A part that can stand anywhere on the lid is held over the
//! holes, a quarter turn at a time, until it is bolted down. Out past either
//! end the winch goes to the bumper there. What is in the stores is picked
//! from a list. The keys go from part to part, or in the low view over the
//! settings.
//! Where there is a welder the frame itself can be cut to another size: chosen
//! first, drawn round the rover, and paid for when it is done.
//! What may go where is the game's business (`tango_core::game::bench`).

use crate::{CamMode, Play};
use bevy::prelude::*;
use tango_core::frame::{Cut, Frame, STOCK};
use tango_core::kit::{End, Fitting, HOLE, Mount, Spot, Turn};
use tango_core::rover::RoverSpec;
use tango_core::setup::Dial;

/// Shared by the workshop camera, pointer rays and fitting outlines.
pub const FOV: f32 = 1.05;
/// How far past the edge of the lid the pointer still means the lid, m.
const EDGE: f32 = 0.06;
/// How far round a winch on a bumper the pointer still means the bumper, m.
const ROUND: f32 = 0.07;
/// How many holes a part follows the pointer over to a place that is free.
const SNAP: i32 = 2;
/// How long a key is held before the part keeps going, and then between
/// one hole and the next, s.
const HOLD: f32 = 0.3;
const REPEAT: f32 = 0.07;
/// A row of the list of what is in the stores, in screen heights.
pub const ROW: Vec2 = Vec2::new(0.34, 0.03);

#[derive(Default)]
pub struct Hand {
    pub camera: crate::chase::Chase,
    pub angle: Angle,
    /// How far the camera has gone over from the rover to a part, m.
    pub lean: Vec3,
    /// It goes to a part that is stepped to, and back to the rover for a view.
    seek: bool,
    from_mount: bool,
    /// The pointer, in screen heights from the centre, down positive.
    pub cursor: Vec2,
    /// The pointer was the last thing used, not the keys.
    pub pointing: bool,
    /// Which setting is chosen, counted down the card of the low view.
    pub setting: usize,
    /// The part that has been picked up.
    pub part: Option<usize>,
    /// Which hole it is held over, if it is one that goes anywhere.
    pub over: Mount,
    /// It is held away from the rover: put down, it lies on the ground.
    pub off: bool,
    /// The size of frame that has been marked out and not yet cut.
    pub marked: Option<Frame>,
    /// How many times the length of a standard rover this one is.
    size: f32,
    /// How many times as wide as it is high the screen was, last drawn.
    pub aspect: f32,
    /// How long until a held key moves it again, s.
    wait: f32,
}

#[derive(Default, Clone, Copy)]
pub enum Angle {
    #[default]
    Quarter,
    Lid,
    /// Low down, with the settings beside it.
    Wheels,
}

impl Hand {
    pub fn change_view(&mut self) {
        self.look(match self.angle {
            Angle::Quarter => Angle::Lid,
            Angle::Lid => Angle::Wheels,
            Angle::Wheels => Angle::Quarter,
        });
    }

    pub fn look(&mut self, angle: Angle) {
        self.angle = angle;
        self.marked = None;
        self.frame();
        (self.pointing, self.seek) = (false, false);
    }

    fn frame(&mut self) {
        // Nose up over the bolt pattern. Low enough to see the ride height, and
        // high enough to see a wider frame marked out.
        let (yaw, pitch, distance) = match self.angle {
            Angle::Quarter => (-0.94, 0.68, 1.32),
            Angle::Lid => (0.0, 1.55, 1.08),
            Angle::Wheels => (-1.15, 0.3, 1.4),
        };
        self.camera.orbit = Vec2::new(yaw, pitch);
        self.camera.distance = distance * self.size.max(1.0);
    }

    /// Stand back far enough for a rover this size.
    fn stand_back(&mut self, spec: &RoverSpec) {
        let was = self.size.max(1.0);
        self.size = (spec.hull().1.z / STOCK.z).max(spec.body_half.x / STOCK.x);
        self.camera.distance *= self.size.max(1.0) / was;
    }

    pub fn adjust(&mut self, orbiting: bool, motion: Vec2, scroll: f32) {
        if orbiting {
            self.camera.orbit.x = crate::camera::wrap(self.camera.orbit.x + motion.x * 0.005);
            self.camera.orbit.y = (self.camera.orbit.y + motion.y * 0.004).clamp(0.04, 1.55);
        }
        self.camera.distance = (self.camera.distance * (-scroll * 0.1).exp()).clamp(0.72, 5.0);
    }
}

/// A part where it is, or a place the part in hand could go.
#[derive(Clone, Copy)]
pub struct Mark {
    pub item: usize,
    pub spot: Spot,
    pub centre: Vec3,
    pub rot: Quat,
    pub half: Vec3,
}

impl Mark {
    pub fn corners(&self) -> [Vec3; 8] {
        std::array::from_fn(|i| {
            let s = |bit: usize| if i & bit == 0 { -1.0 } else { 1.0 };
            self.centre + self.rot * (self.half * Vec3::new(s(1), s(2), s(4)))
        })
    }
}

/// Right and up in the picture, for a view along `forward`.
fn across((_, forward): (Vec3, Vec3)) -> (Vec3, Vec3) {
    let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
    (right, right.cross(forward))
}

/// Where a point in the world is on the screen, in screen heights from its
/// centre, and how far off it is.
pub fn project(view: (Vec3, Vec3), p: Vec3) -> Option<(Vec2, f32)> {
    let (right, up) = across(view);
    let d = p - view.0;
    let depth = d.dot(view.1);
    (depth > 0.05).then(|| (Vec2::new(d.dot(right), -d.dot(up)) / (depth * 2.0 * (FOV * 0.5).tan()), depth))
}

/// The line of sight through a point on the screen.
fn sight(view: (Vec3, Vec3), cursor: Vec2) -> Vec3 {
    let (right, up) = across(view);
    let q = cursor * 2.0 * (FOV * 0.5).tan();
    view.1 + right * q.x - up * q.y
}

/// The same hole, or the nearest that keeps the whole part over the lid.
fn on_lid(f: Fitting, at: Mount, spec: &RoverSpec) -> Mount {
    if at.low {
        return at;
    }
    let half = f.room(&f.tried(at, spec)).1;
    let holes = |v: f32| (v / HOLE + 0.01).floor() as i8;
    let x = holes(spec.body_half.x - half.x).max(0);
    let (first, last) = (-holes(-spec.end(End::Nose) - half.z), holes(spec.end(End::Tail) - half.z));
    Mount { x: at.x.clamp(-x, x), z: at.z.clamp(first, last), ..at }
}

impl Play {
    /// The settings there are to turn: none until it has its wheels under it.
    pub fn bench_dials(&self) -> &'static [Dial] {
        let spec = &self.game.rover.spec;
        if !spec.rolls() {
            &[]
        } else if spec.gearbox == tango_core::gearing::Gearbox::Fixed {
            &Dial::ALL[..Dial::ALL.len() - 1]
        } else {
            &Dial::ALL
        }
    }

    /// The ways the frame can be cut here: none without a welder.
    pub fn bench_cuts(&self) -> &'static [Cut] {
        if self.game.at_welder() { &Cut::ALL } else { &[] }
    }

    /// The hose follows the frame adjustments once the tyres are on.
    pub fn bench_pressure(&self) -> Option<usize> {
        self.game.rover.spec.rolls().then(|| self.bench_dials().len() + self.bench_cuts().len())
    }

    /// The keys are on the settings, not on the parts.
    pub fn bench_setting(&self) -> bool {
        matches!(self.hand.angle, Angle::Wheels)
    }

    /// How many settings there are in the low view, or parts within reach in
    /// the others.
    pub fn bench_rows(&self) -> usize {
        if self.bench_setting() {
            self.bench_dials().len() + self.bench_cuts().len() + usize::from(self.bench_pressure().is_some())
        } else {
            self.game.bench_parts().len()
        }
    }

    /// Which way of cutting the frame is chosen.
    pub fn bench_cut(&self) -> Option<Cut> {
        let row = self.hand.setting.checked_sub(self.bench_dials().len()).filter(|_| self.bench_setting())?;
        self.bench_cuts().get(row).copied()
    }

    /// The frame as it is marked out, or as it stands.
    pub fn bench_frame(&self) -> Frame {
        self.hand.marked.unwrap_or(self.game.setup.frame)
    }

    /// Mark the frame out some notches longer or wider. Nothing is cut yet.
    fn bench_mark(&mut self, cut: Cut, by: i8) -> bool {
        let was = self.bench_frame();
        let now = was.by(cut, by);
        self.hand.marked = Some(now).filter(|f| *f != self.game.setup.frame);
        now != was
    }

    /// Cut the frame as it is marked out, or say why not.
    pub fn bench_weld(&mut self) -> bool {
        let Some(to) = self.hand.marked else { return false };
        match self.game.weld(to) {
            Ok(()) => {
                self.hand.marked = None;
                self.hand.stand_back(&self.game.rover.spec);
                true
            }
            Err(why) => {
                self.say(why);
                false
            }
        }
    }

    /// Where a part comes among those within reach.
    fn bench_row(&self, item: usize) -> Option<usize> {
        self.game.bench_parts().iter().position(|i| *i == item)
    }

    /// The chosen part, in the views that have the keys on the parts.
    pub fn bench_part(&self) -> Option<usize> {
        self.game.bench_parts().get(self.bench.filter(|_| !self.bench_setting())?).copied()
    }

    /// Where the part just stepped to lies, if it is loose.
    pub fn bench_loose(&self) -> Option<Vec3> {
        let i = self.bench_part().filter(|_| self.hand.seek && self.hand.part.is_none())?;
        (self.game.spot_of(i) == Spot::Ground && !self.game.in_store(i)).then(|| self.game.items[i].pos)
    }

    /// What the stores here have, down the left of the picture: each part and
    /// the middle of its row, in screen heights from the centre. The driver's
    /// own come first, then a gap, and then what is for sale.
    pub fn bench_list(&self) -> Vec<(usize, Vec2)> {
        if self.bench.is_none() || self.bench_setting() {
            return Vec::new();
        }
        let aspect = if self.hand.aspect > 0.0 { self.hand.aspect } else { 1.6 };
        let x = ROW.x * 0.5 + 0.02 - aspect * 0.5;
        let mut y = -0.42;
        let mut selling = false;
        let parts = self.game.bench_parts().into_iter().filter(|i| self.game.in_store(*i));
        parts
            .map(|i| {
                if !std::mem::replace(&mut selling, self.game.owing(i).is_some()) && selling {
                    y += ROW.y * 1.5;
                }
                y += ROW.y;
                (i, Vec2::new(x, y))
            })
            .collect()
    }

    /// The part in the list under the pointer.
    pub fn bench_listed(&self) -> Option<usize> {
        let on = |at: Vec2| (self.hand.cursor - at).abs().cmple(ROW * 0.5).all();
        self.bench_list().into_iter().find(|(_, at)| self.hand.pointing && on(*at)).map(|(i, _)| i)
    }

    /// Whether the part with this tag is chosen.
    #[cfg(test)]
    pub fn bench_on(&self, tag: &str) -> bool {
        self.bench_part().is_some_and(|i| self.game.items[i].tag == tag)
    }

    /// The part in hand that can be bolted anywhere on the lid.
    pub fn bench_held(&self) -> Option<(usize, Fitting)> {
        let i = self.hand.part?;
        Fitting::of(self.game.items[i].kind).filter(|f| f.movable()).map(|f| (i, f))
    }

    /// On to the next part or setting, or back.
    pub fn bench_step(&mut self, by: i32) {
        if let Some(part) = self.bench {
            let setting = self.bench_setting();
            let was = if setting { self.hand.setting } else { part };
            let to = (was as i32 + by).rem_euclid(self.bench_rows().max(1) as i32) as usize;
            if setting { self.hand.setting = to } else { self.bench = Some(to) }
            (self.hand.pointing, self.hand.part, self.hand.seek) = (false, None, true);
            if self.bench_cut().is_none() {
                self.hand.marked = None;
            }
        }
    }

    /// How many parts within reach are on the rover, off it, and for sale.
    pub fn bench_count(&self) -> [usize; 3] {
        let mut n = [0; 3];
        for i in self.game.bench_parts() {
            n[if self.game.owing(i).is_some() { 2 } else { usize::from(self.game.spot_of(i) == Spot::Ground) }] += 1;
        }
        n
    }

    /// Over from the driver's own parts to what is for sale, or back.
    pub fn bench_hop(&mut self) {
        if self.bench.is_none() || self.bench_setting() {
            return;
        }
        let parts = self.game.bench_parts();
        let sale = |i: &usize| self.game.owing(*i).is_some();
        let selling = self.bench_part().is_some_and(|i| sale(&i));
        if let Some(to) = parts.iter().find(|i| sale(i) != selling) {
            self.bench_choose(*to);
        }
    }

    /// Go straight to one part, as if the keys had stepped to it.
    pub fn bench_choose(&mut self, item: usize) {
        if let Some(row) = self.bench_row(item) {
            self.bench = Some(row);
            (self.hand.pointing, self.hand.part, self.hand.seek) = (false, None, true);
        }
    }

    /// Take the spanners off the post, or hang them back.
    pub fn toggle_bench(&mut self) {
        if self.bench.is_some() {
            self.hang_up();
        } else if self.game.at_post() {
            self.mouse_arm = false;
            self.driver = None;
            self.held = Default::default();
            self.hand = Hand { from_mount: self.cam == CamMode::Mount, ..default() };
            self.hand.frame();
            self.hand.stand_back(&self.game.rover.spec);
            self.cam = CamMode::Chase;
            self.bench = Some(0);
        } else {
            self.say(tango_core::game::NO_SPANNERS);
        }
    }

    pub fn hang_up(&mut self) {
        if self.bench.take().is_some() {
            if self.hand.from_mount && self.cam == CamMode::Chase {
                self.cam = CamMode::Mount;
            }
            self.hand = Hand::default();
        }
    }

    /// Turn the chosen setting by a hole, or take the chosen part off or put
    /// it back on. Says whether anything moved.
    pub fn bench_turn(&mut self, by: i8) -> bool {
        self.hand.pointing = false;
        if self.bench.is_none() {
            return false;
        }
        if self.bench_setting() {
            let row = self.hand.setting;
            if let Some(dial) = self.bench_dials().get(row) {
                return self.game.turn_dial(*dial, by);
            }
            if let Some(cut) = self.bench_cut() {
                return self.bench_mark(cut, by);
            }
            return Some(row) == self.bench_pressure() && self.game.at_post() && by != 0 && self.game.rover.tyres.service(by < 0);
        }
        let Some(i) = self.bench_part() else { return false };
        self.hand.part = None;
        let spots = self.spots(i);
        let at = spots.iter().position(|s| *s == self.game.spot_of(i)).unwrap_or(0) as i32;
        let to = (at + by as i32).clamp(0, spots.len() as i32 - 1);
        if at == 0 && by < 0 {
            return self.game.owing(i).is_none() && self.bench_place(i, Spot::Ground);
        }
        to != at && self.bench_put(i, spots[to as usize])
    }

    /// Where the keys can put a part: on the ground, then on the rover.
    fn spots(&self, i: usize) -> Vec<Spot> {
        match Fitting::of(self.game.items[i].kind) {
            Some(f @ Fitting::Winch) => {
                let (spec, last) = (&self.game.rover.spec, self.last_mount(f));
                let lid = if last.low { f.nearest(f.at_end(End::Nose, spec), spec) } else { Some(last) };
                let bumpers = [End::Nose, End::Tail].map(|end| Spot::At(Mount::bumper(end)));
                [Spot::Ground].into_iter().chain(bumpers).chain(lid.map(Spot::At)).collect()
            }
            Some(f) if f.movable() => vec![Spot::Ground, Spot::At(self.last_mount(f))],
            Some(f) => f.spots().to_vec(),
            None => Vec::new(),
        }
    }

    /// Where a part stands, or the nearest free place to where it last did.
    fn last_mount(&self, f: Fitting) -> Mount {
        let spec = &self.game.rover.spec;
        let last = self.game.kit.layout.mount(f).unwrap_or_default();
        f.nearest(last, spec).unwrap_or(last)
    }

    /// The chosen part: picked up, or put down, if it goes anywhere
    /// on the lid; on to its next place if not.
    pub fn bench_cycle(&mut self) {
        self.hand.pointing = false;
        if self.bench_held().is_some() {
            return self.bench_down();
        }
        if self.bench_cut().is_some() {
            self.bench_weld();
            return;
        }
        let Some(i) = self.bench_part() else { return };
        self.bench_take(i);
        if self.bench_held().is_none() {
            let spots = self.spots(i);
            let at = spots.iter().position(|s| *s == self.game.spot_of(i)).unwrap_or(0);
            self.bench_put(i, spots[(at + 1) % spots.len()]);
        }
    }

    /// Pick a part up. Nothing comes off the rover until it is put down.
    pub fn bench_take(&mut self, i: usize) {
        self.hand.marked = None;
        self.hand.part = Some(i);
        if let Some((_, f)) = self.bench_held() {
            self.hand.over = self.last_mount(f);
            // Pointed at on the ground, it stays there until the pointer moves.
            self.hand.off = self.hand.pointing && self.game.spot_of(i) == Spot::Ground;
        }
    }

    /// Left or a click beside the rover takes an owned part out of stores.
    /// Dropping it back over the list cancels the withdrawal.
    fn bench_place(&mut self, i: usize, spot: Spot) -> bool {
        if spot != Spot::Ground || !self.game.in_store(i) {
            return self.bench_put(i, spot);
        }
        self.hand.part = None;
        if self.bench_listed().is_some() || self.game.owing(i).is_some() {
            return true;
        }
        if let Err(why) = self.game.dispense(i) {
            self.say(why);
            return false;
        }
        self.bench_choose(i);
        true
    }

    /// Put down the part held over the lid. It stays in hand if it will not go.
    fn bench_down(&mut self) {
        if let Some((i, _)) = self.bench_held() {
            let spot = if self.hand.off { Spot::Ground } else { Spot::At(self.hand.over) };
            if !self.bench_place(i, spot) {
                self.hand.part = Some(i);
            }
        }
    }

    /// What stops the part in hand being bolted where it is held.
    pub fn bench_clash(&self) -> Option<&'static str> {
        let (_, f) = self.bench_held().filter(|_| !self.hand.off)?;
        f.clash(self.hand.over, &self.game.rover.spec)
    }

    /// Point somewhere on the screen. A part in hand follows over the holes.
    pub fn bench_point(&mut self, cursor: Vec2) {
        (self.hand.cursor, self.hand.pointing) = (cursor, true);
        let Some((_, f)) = self.bench_held() else { return };
        if self.bench_listed().is_some() {
            self.hand.off = true;
            return;
        }
        let spec = &self.game.rover.spec;
        let (at, rot) = self.game.shown_rover();
        let inv = rot.inverse();
        let (eye, ray) = (inv * (self.view.0 - at) - spec.body_offset, inv * sight(self.view, cursor));
        // It is held by its middle.
        let height = spec.body_half.y + f.room(spec).1.y;
        let t = (height - eye.y) / ray.y;
        let p = eye + ray * t;
        let over_lid = t > 0.0 && p.x.abs() <= spec.body_half.x && p.z >= spec.end(End::Nose) && p.z <= spec.end(End::Tail);
        if f == Fitting::Winch && !over_lid {
            let bumper = [End::Nose, End::Tail].map(Mount::bumper).into_iter().find(|m| {
                let (c, half) = f.room(&f.tried(*m, spec));
                let c = c - spec.body_offset;
                let t = (c.y - eye.y) / ray.y;
                let off = (eye + ray * t - c).abs();
                t > 0.0 && off.x < half.x + ROUND && off.z < half.z + ROUND
            });
            if let Some(m) = bumper {
                (self.hand.over, self.hand.off) = (m, false);
                return;
            }
        }
        self.hand.off = !t.is_finite() || t <= 0.0 || p.x.abs() > spec.body_half.x + EDGE || p.z < spec.end(End::Nose) - EDGE || p.z > spec.end(End::Tail) + EDGE;
        if self.hand.off {
            return;
        }
        let want = on_lid(f, Mount::near(p, self.hand.over.turn), spec);
        let far = |m: &Mount| (m.x as i32 - want.x as i32).pow(2) + (m.z as i32 - want.z as i32).pow(2);
        self.hand.over = f.nearest(want, spec).filter(|m| far(m) <= SNAP * SNAP).unwrap_or(want);
    }

    /// The keys on a part in hand: over by a hole, the way the player sees
    /// it, and again while they are held.
    pub fn bench_slide(&mut self, push: Vec2, tapped: bool, dt: f32) {
        self.hand.wait -= dt;
        let Some((_, f)) = self.bench_held().filter(|_| push != Vec2::ZERO) else { return };
        if !tapped && self.hand.wait > 0.0 {
            return;
        }
        self.hand.wait = if tapped { HOLD } else { REPEAT };
        self.hand.pointing = false;
        let spec = &self.game.rover.spec;
        // The first push brings one off the ground over to the rover.
        if !std::mem::take(&mut self.hand.off) {
            let (_, up) = across(self.view);
            let ahead = self.game.shown_rover().1.inverse() * (self.view.1 + up);
            let side = Turn::ALL.into_iter().max_by(|a, b| a.out().dot(ahead).total_cmp(&b.out().dot(ahead))).unwrap_or_default();
            let by = side.out() * push.y + side.by(1).out() * push.x;
            let over = &mut self.hand.over;
            if let Some(end) = over.on_bumper() {
                // Pushed in off the bumper, it is over that end of the lid.
                if by.z * end.sign() < 0.0 {
                    *over = on_lid(f, Mount::new(0, (100.0 * end.sign()) as i8, over.turn), spec);
                }
                return;
            }
            let on = Mount { z: over.z + by.z as i8, ..*over };
            if f == Fitting::Winch && by.z != 0.0 && on_lid(f, on, spec).z == over.z {
                // And pushed on past the edge, on the bumper.
                *over = Mount::bumper(if by.z < 0.0 { End::Nose } else { End::Tail });
                return;
            }
            (over.x, over.z) = (over.x + by.x as i8, over.z + by.z as i8);
        }
        self.hand.over = on_lid(f, self.hand.over, spec);
    }

    /// A part in hand, a quarter turn round, clockwise from above.
    pub fn bench_twist(&mut self, quarters: i32) {
        if let Some((_, f)) = self.bench_held() {
            // On a bumper it can only face out: round is over to the other.
            if let Some(end) = self.hand.over.on_bumper() {
                self.hand.over = Mount::bumper(if end == End::Nose { End::Tail } else { End::Nose });
                return;
            }
            let over = Mount { turn: self.hand.over.turn.by(quarters), ..self.hand.over };
            self.hand.over = on_lid(f, over, &self.game.rover.spec);
        }
    }

    /// Put a part somewhere, or say what is in the way.
    pub fn bench_put(&mut self, i: usize, spot: Spot) -> bool {
        self.hand.part = None;
        let chosen = self.bench.and_then(|row| self.game.bench_parts().get(row).copied());
        match self.game.bench_put(i, spot) {
            Ok(()) => {
                // Whatever else is now in reach, the same part stays chosen.
                self.bench = chosen.and_then(|p| self.bench_row(p)).or(self.bench);
                // Stay with the rover, and do not go off after what came off it.
                self.hand.seek = false;
                true
            }
            Err(why) => {
                self.say(why);
                false
            }
        }
    }

    /// The rover as it would be with the frame that is marked out, as boxes:
    /// the hull, then each tyre.
    pub fn bench_ghost(&self) -> Vec<Mark> {
        let Some(frame) = self.hand.marked else { return Vec::new() };
        let game = &self.game;
        let (at, rot) = game.shown_rover();
        let mut spec = tango_core::setup::Setup { frame, ..game.setup }.spec();
        spec.axle = game.rover.spec.axle;
        let (o, h) = spec.hull();
        let boxed = |centre: Vec3, half: Vec3| Mark { item: 0, spot: Spot::On, centre: at + rot * centre, rot, half };
        let tyre = Vec3::new(spec.tyre_half(), spec.wheel_radius, spec.wheel_radius);
        let drop = Vec3::Y * (spec.strut - spec.travel * 0.4);
        std::iter::once(boxed(o, h)).chain(spec.wheels.iter().map(|w| boxed(w.attach - drop, tyre))).collect()
    }

    /// What there is to point at: every part where it is, or with one in
    /// hand, everywhere on the rover that one goes. One that goes anywhere
    /// on the lid is shown where it is held.
    pub fn bench_marks(&self) -> Vec<Mark> {
        let game = &self.game;
        let (at, rot) = game.shown_rover();
        let on_rover = |item: usize, fitting: Fitting, spot: Spot, spec: &RoverSpec| {
            let (centre, half) = fitting.room(spec);
            Mark { item, spot, centre: at + rot * centre, rot, half }
        };
        let fitting = |i: usize| Fitting::of(game.items[i].kind);
        if let Some((i, f)) = self.bench_held() {
            let over = self.hand.over;
            return if self.hand.off { Vec::new() } else { vec![on_rover(i, f, Spot::At(over), &f.tried(over, &game.rover.spec))] };
        }
        if let Some(i) = self.hand.part {
            let Some(f) = fitting(i) else { return Vec::new() };
            return f
                .spots()
                .iter()
                .filter(|s| **s != Spot::Ground)
                .map(|&spot| {
                    let mut spec = game.rover.spec.clone();
                    spec.axle |= f == Fitting::Axle;
                    spec.layout = spec.layout.with(f, spot);
                    let mut mark = on_rover(i, f, spot, &spec);
                    // Offer one target over each hub for the two rack settings.
                    if f == Fitting::Axle {
                        mark.half.x *= 0.5;
                        mark.centre += rot * Vec3::X * if spot == Spot::Steer { mark.half.x } else { -mark.half.x };
                    }
                    mark
                })
                .collect();
        }
        game.bench_parts()
            .into_iter()
            .filter(|i| !game.in_store(*i))
            .filter_map(|i| {
                let it = &game.items[i];
                Some(match game.spot_of(i) {
                    Spot::Ground => Mark { item: i, spot: Spot::Ground, centre: it.pos, rot: it.rot, half: it.half },
                    spot => on_rover(i, fitting(i)?, spot, &game.rover.spec),
                })
            })
            .collect()
    }

    /// The mark under the pointer: the one it is most nearly in the middle of.
    /// The rack goes round what stands on the lid, so it comes last.
    pub fn bench_over(&self) -> Option<Mark> {
        if self.bench_held().is_some() {
            return self.bench_marks().pop();
        }
        let round = |m: &Mark| Fitting::of(self.game.items[m.item].kind) == Some(Fitting::Rack);
        self.bench_marks()
            .into_iter()
            .filter_map(|m| {
                let (p, depth) = project(self.view, m.centre)?;
                let size = (m.half.length() * 0.75 / (depth * 2.0 * (FOV * 0.5).tan())).max(0.02) + 0.012;
                Some((p.distance(self.hand.cursor) / size, m))
            })
            .filter(|(off, _)| *off < 1.0)
            .min_by(|a, b| round(&a.1).cmp(&round(&b.1)).then(a.0.total_cmp(&b.0)))
            .map(|(_, m)| m)
    }

    /// Pick up the part under the pointer, or put down the one in hand: in
    /// the place pointed at, or on the ground.
    pub fn bench_click(&mut self) {
        self.hand.pointing = true;
        if self.bench_held().is_some() {
            return self.bench_down();
        }
        let listed = self.bench_listed();
        let over = self.bench_over().filter(|_| listed.is_none());
        if let Some(i) = self.hand.part.take() {
            self.bench_place(i, over.map_or(Spot::Ground, |m| m.spot));
        } else if let Some(i) = listed.or(over.map(|m| m.item)) {
            self.bench_take(i);
            self.bench = self.bench_row(i).or(self.bench);
        }
    }
}

/// How a new game opens: in the depot's workshop with the spanners out, and
/// the frame, up on its blocks, waiting for its first part.
pub fn opening(play: &mut Play) {
    play.game.begin_in_workshop();
    settle(&mut play.game);
    play.toggle_bench();
    // Back far enough to have the parts on the floor in view.
    play.hand.camera.orbit = Vec2::new(-0.5, 0.8);
    play.hand.camera.distance = 2.3;
}

/// The post checks actual wheel contact. Settle before taking the spanners.
fn settle(game: &mut tango_core::game::Game) {
    let clock = game.clock;
    for _ in 0..60 {
        game.tick(&Default::default(), 1.0 / 60.0);
    }
    game.clock = clock;
    game.events.clear();
}

/// Fresh playtest only. Use the open ground by Tern Holm's live post,
/// facing down the road, with every part there is in the stores.
pub fn test_yard(play: &mut Play) {
    let game = &mut play.game;
    game.own_all();
    let centre = Vec2::new(3136.0, 3202.0);
    game.place_rover(centre, 0.0);
    game.store_all();
    // The wagon stands behind, ready to back up to.
    if let Some(w) = game.items.iter_mut().find(|it| tango_core::wagon::towable(it.kind)) {
        *w = tango_core::wagon::standing(&game.world, centre + Vec2::new(0.0, 2.6), 0.0).tagged(w.tag);
    }
    settle(game);
    play.toggle_bench();
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::kit::CRANE_HOME;
    use tango_core::rover::Controls;

    #[test]
    fn tyre_equipment_bought_and_driven_independently() {
        use crate::input::tests::{driving_desk, hold, play, tap};
        use KeyCode::*;
        let mut app = driving_desk();
        let hall = play(&app).game.world.plots.halls[0];
        app.world_mut().resource_mut::<Play>().game.place_rover(hall.centre, hall.yaw);
        app.world_mut().resource_mut::<Play>().game.stores.credit = 7;
        for _ in 0..90 { app.update(); }
        let choose = |app: &mut App, tag: &str, key| {
            for _ in 0..play(app).bench_rows() {
                if play(app).bench_on(tag) {
                    tap(app, &[key]);
                    return;
                }
                tap(app, &[KeyS]);
            }
            panic!("missing {tag}");
        };
        let reading = |app: &App| {
            let game = &play(app).game;
            game.rover.spec.gauge.then(|| game.rover.tyres.pressure())
        };
        tap(&mut app, &[KeyB]);
        assert!(!play(&app).game.rover.tyres.soft && reading(&app).is_none());
        tap(&mut app, &[KeyU]);
        for _ in 0..2 { tap(&mut app, &[KeyV]); }
        tap(&mut app, &[KeyW]);
        tap(&mut app, &[KeyA]);
        assert_eq!(play(&app).game.rover.tyres.pressure(), 30.0);
        for _ in 0..2 { tap(&mut app, &[KeyV]); }
        choose(&mut app, "kit-gauge", KeyD);
        tap(&mut app, &[KeyU]);
        tap(&mut app, &[KeyB]);
        assert!(play(&app).game.rover.tyres.soft);
        assert_eq!(reading(&app), Some(30.0));

        tap(&mut app, &[KeyU]);
        choose(&mut app, "kit-gauge", KeyA);
        choose(&mut app, "kit-pump", KeyD);
        tap(&mut app, &[KeyU]);
        tap(&mut app, &[KeyB]);
        for _ in 0..60 { app.update(); }
        let inflated = play(&app).game.rover.tyres.pressure();
        assert!((38.0..42.0).contains(&inflated) && reading(&app).is_none(), "{inflated}");

        tap(&mut app, &[KeyU]);
        choose(&mut app, "kit-gauge", KeyD);
        tap(&mut app, &[KeyU]);
        assert_eq!(play(&app).game.stores.credit, 0);
        let start = reading(&app).unwrap();
        hold(&mut app, &[KeyB, KeyW]);
        hold(&mut app, &[KeyW]);
        for _ in 0..24 { app.update(); }
        assert!(play(&app).game.rover.speed() > 0.1);
        assert!(reading(&app).unwrap() < start - 5.0);
    }

    /// On from part to part to this one.
    fn go_to(play: &mut Play, tag: &str) {
        for _ in 0..play.bench_rows() {
            if play.bench_on(tag) {
                return;
            }
            play.bench_step(1);
        }
        panic!("no {tag} within reach");
    }

    #[test]
    fn a_new_game_is_built_with_the_pointer_and_the_part_stays_chosen() {
        let mut play = Play::fresh(42);
        play.go(crate::play::Exit::Game(None));
        assert!(play.bench.is_some() && play.game.kit.fitted.is_empty());
        // No settings to turn before there are wheels to turn them for.
        assert!(play.bench_dials().is_empty() && play.bench_on("kit-front"));
        let r = &play.game.rover;
        let eye = r.pos + r.rot * Vec3::new(1.6, 1.4, 0.0);
        play.view = (eye, (r.pos - eye).normalize());
        for (tag, spot) in [("kit-front", Spot::On), ("kit-back", Spot::On), ("kit-battery", Spot::On), ("kit-drive", Spot::Back)] {
            point_at(&mut play, tag, Spot::Ground);
            play.bench_click();
            assert!(play.hand.part.is_some(), "{tag} is picked up off the floor");
            point_at(&mut play, tag, spot);
            play.bench_click();
            assert!(play.bench_on(tag), "something else is chosen after {tag}");
        }
        assert!(play.game.kit.wanting().is_empty() && !play.bench_dials().is_empty());
        // Round to the other axle, by the pointer again.
        point_at(&mut play, "kit-drive", Spot::Back);
        play.bench_click();
        point_at(&mut play, "kit-drive", Spot::Front);
        play.bench_click();
        let i = play.bench_part().unwrap();
        assert_eq!(play.game.spot_of(i), Spot::Front);
        assert!(play.game.rover.spec.wheels[0].driven && !play.game.rover.spec.wheels[2].driven);
    }

    #[test]
    fn workshop_opens_with_every_part_and_a_clear_drive_out() {
        let mut play = Play::fresh(42);
        play.game.strip_kit();
        test_yard(&mut play);
        assert!(play.bench.is_some());
        let parts = play.game.bench_parts();
        assert_eq!(parts.len(), play.game.items.iter().filter(|it| Fitting::of(it.kind).is_some()).count());
        go_to(&mut play, "kit-axle");
        assert!(play.bench_turn(1));
        assert_eq!(play.game.rover.wheels.len(), 6);
        play.toggle_bench();
        let start = play.game.rover.pos;
        for _ in 0..120 {
            play.game.tick(&Controls { throttle: 1.0, ..Default::default() }, 1.0 / 60.0);
        }
        assert!(play.game.rover.pos.z < start.z - 2.0);
        for i in parts {
            let it = &play.game.items[i];
            if !play.game.kit.wears(it.tag) {
                assert!(play.game.in_store(i), "{}", it.tag);
            }
        }
    }

    /// Spanners out in the depot yard, seen from above and to one side.
    fn bench() -> Play {
        let mut play = Play::fresh(42);
        for _ in 0..90 {
            play.game.tick(&Controls::default(), 1.0 / 60.0);
        }
        play.toggle_bench();
        assert!(play.bench.is_some());
        let r = &play.game.rover;
        let eye = r.pos + r.rot * Vec3::new(1.6, 1.4, 0.0);
        play.view = (eye, (r.pos - eye).normalize());
        play
    }

    fn point_at(play: &mut Play, tag: &str, spot: Spot) {
        let mark = play.bench_marks().into_iter().find(|m| play.game.items[m.item].tag == tag && m.spot == spot).expect("it is there to point at");
        play.bench_point(project(play.view, mark.centre).unwrap().0);
    }

    /// Point where a part in hand would have its middle over this hole.
    fn hold_over(play: &mut Play, m: Mount) {
        let (_, f) = play.bench_held().unwrap();
        let (at, rot) = play.game.shown_rover();
        let p = at + rot * f.room(&f.tried(m, &play.game.rover.spec)).0;
        play.bench_point(project(play.view, p).unwrap().0);
    }

    #[test]
    fn a_part_is_picked_up_and_bolted_down_anywhere_with_the_pointer() {
        let mut play = bench();
        point_at(&mut play, "kit-crane", Spot::At(CRANE_HOME));
        play.bench_click();
        assert!(play.hand.part.is_some());
        let to = Mount::new(4, 3, Turn::Right);
        play.bench_twist(1);
        hold_over(&mut play, to);
        assert_eq!((play.hand.over, play.bench_clash()), (to, None));
        play.bench_click();
        assert_eq!((play.game.kit.layout.crane, play.hand.part), (Some(to), None));
        // Picked up again from inside the rack, and put down on nothing: it
        // goes on the ground.
        point_at(&mut play, "kit-crane", Spot::At(to));
        play.bench_click();
        play.bench_point(Vec2::new(0.7, 0.45));
        assert!(play.hand.off);
        play.bench_click();
        assert_eq!(play.game.kit.layout.crane, None);
    }

    #[test]
    fn a_part_that_will_not_go_there_stays_in_hand() {
        let mut play = bench();
        play.game.fit(Fitting::Winch);
        let winch = play.game.kit.layout.winch;
        point_at(&mut play, "kit-winch", Spot::At(winch));
        play.bench_click();
        // Straight over the crane, by the keys: they do not slide past it.
        play.hand.over = CRANE_HOME;
        assert_eq!(play.bench_clash(), Some("THE CRANE IS THERE"));
        play.bench_cycle();
        assert!(play.hand.part.is_some());
        assert_eq!(play.game.kit.layout.winch, winch);
    }

    #[test]
    fn the_keys_move_a_part_hole_by_hole_as_it_is_seen() {
        let mut play = bench();
        go_to(&mut play, "kit-crane");
        play.bench_cycle();
        assert_eq!(play.hand.over, CRANE_HOME);
        // Seen from the right, the nose is to the right and away is left.
        play.bench_slide(Vec2::NEG_X, true, 0.0);
        assert_eq!(play.hand.over, Mount { z: CRANE_HOME.z + 1, ..CRANE_HOME });
        play.bench_slide(Vec2::Y, true, 0.0);
        assert_eq!(play.hand.over.x, -1);
        // Held down, it waits and then runs on, and stops at the edge.
        play.bench_slide(Vec2::NEG_X, false, 0.1);
        assert_eq!(play.hand.over.z, CRANE_HOME.z + 1);
        for _ in 0..80 {
            play.bench_slide(Vec2::NEG_X, false, 0.1);
        }
        assert_eq!(play.hand.over.z, 13);
        play.bench_twist(-1);
        play.bench_cycle();
        assert_eq!(play.game.kit.layout.crane, Some(Mount::new(-1, 13, Turn::Left)));
    }

    #[test]
    fn the_winch_goes_to_either_bumper_with_the_pointer_the_keys_and_the_list() {
        let mut play = bench();
        play.game.fit(Fitting::Winch);
        let [front, rear] = [End::Nose, End::Tail].map(Mount::bumper);
        // By the pointer, from one end to the other.
        point_at(&mut play, "kit-winch", Spot::At(front));
        play.bench_click();
        hold_over(&mut play, rear);
        assert_eq!((play.hand.over, play.hand.off, play.bench_clash()), (rear, false, None));
        play.bench_click();
        assert_eq!(play.game.kit.layout.winch, rear);
        // By the keys, up onto the lid from there and off it again. Seen from
        // the right, the nose is to the right.
        let winch = play.game.bench_parts().into_iter().position(|i| play.game.items[i].tag == "kit-winch").unwrap();
        play.bench = Some(winch);
        play.bench_cycle();
        play.bench_slide(Vec2::X, true, 0.0);
        assert!(!play.hand.over.low && play.hand.over.z > 0);
        play.bench_slide(Vec2::NEG_X, true, 0.0);
        assert_eq!(play.hand.over, rear);
        play.bench_twist(1);
        assert_eq!(play.hand.over, front);
        play.bench_cycle();
        assert_eq!(play.game.kit.layout.winch, front);
        // And on along its places: off, front, rear, then the lid.
        assert!(play.bench_turn(1) && play.game.kit.layout.winch == rear);
        assert!(play.bench_turn(1) && !play.game.kit.layout.winch.low);
        assert!(play.bench_turn(-1) && play.game.kit.layout.winch == rear);
    }

    #[test]
    fn the_axle_can_be_unlocked_by_hand_and_pinned_with_the_keys() {
        let mut play = bench();
        play.game.fit(Fitting::Axle);
        point_at(&mut play, "kit-axle", Spot::On);
        play.bench_click();
        let axle = play.hand.part.unwrap();
        point_at(&mut play, "kit-axle", Spot::Steer);
        play.bench_click();
        assert_eq!(play.game.spot_of(axle), Spot::Steer);
        assert!(play.bench_turn(-1));
        assert_eq!(play.game.spot_of(axle), Spot::On);
        play.bench_cycle();
        play.toggle_bench();
        let input = Controls { throttle: -0.3, steer: -1.0, ..Default::default() };
        for _ in 0..45 {
            play.game.tick(&input, 1.0 / 60.0);
        }
        let wheels = &play.game.rover.wheels;
        assert!(wheels[0].steer < -0.3 && wheels[2].steer == 0.0 && wheels[4].steer > 0.2);
    }

    #[test]
    fn the_frame_is_marked_out_first_and_cut_when_it_is_paid_for() {
        let mut play = bench();
        assert!(play.bench_cuts().is_empty(), "a post in the yard has no welder");
        play.toggle_bench();
        let hall = play.game.world.plots.halls[0];
        play.game.place_rover(hall.centre, hall.yaw);
        settle(&mut play.game);
        play.toggle_bench();
        play.hand.angle = Angle::Wheels;
        while play.bench_cut() != Some(Cut::Length) {
            play.bench_step(1);
        }
        let distance = play.hand.camera.distance;
        assert!(play.bench_turn(1) && play.bench_turn(1));
        play.bench_step(1);
        assert!(play.bench_turn(1));
        let want = Frame { long: 2, wide: 1 };
        assert_eq!((play.hand.marked, play.game.setup.frame), (Some(want), Frame::STOCK));
        assert_eq!(play.bench_ghost().len(), 5);
        // Nothing in the book: it stays marked out and nothing is cut.
        play.bench_cycle();
        assert_eq!((play.hand.marked, play.game.setup.frame), (Some(want), Frame::STOCK));
        play.game.stores.credit = 40;
        play.bench_cycle();
        assert_eq!((play.hand.marked, play.game.setup.frame), (None, want));
        assert!(play.game.stores.credit < 40 && play.hand.camera.distance > distance);
        // Marked back, and left for the hose or another view: it is rubbed out again.
        assert!(play.bench_turn(-1) && play.hand.marked.is_some());
        play.bench_step(1);
        assert_eq!(Some(play.hand.setting), play.bench_pressure());
        assert!(play.hand.marked.is_none());
        play.bench_step(-1);
        assert!(play.bench_turn(-1) && play.hand.marked.is_some());
        play.hand.change_view();
        assert!(play.hand.marked.is_none());
    }

    #[test]
    fn the_drivers_own_parts_come_first_and_one_key_goes_to_what_is_for_sale() {
        let mut play = bench();
        play.toggle_bench();
        let hall = play.game.world.plots.halls[0];
        play.game.place_rover(hall.centre, hall.yaw);
        settle(&mut play.game);
        play.toggle_bench();
        let [on, off, sale] = play.bench_count();
        assert!(on > 4 && sale > 4 && on + off + sale == play.bench_rows());
        let selling = |play: &Play| play.game.owing(play.bench_part().unwrap()).is_some();
        assert!(!selling(&play));
        for row in 0..play.bench_rows() {
            assert_eq!(selling(&play), row >= on + off, "row {row}");
            play.bench_step(1);
        }
        play.bench_hop();
        assert!(selling(&play) && play.bench == Some(on + off) && play.bench_loose().is_none());
        play.bench_hop();
        assert!(!selling(&play) && play.bench == Some(0));
        // Left takes the lamps off, then brings them out onto the floor.
        go_to(&mut play, "kit-lamps");
        let lamps = play.bench_part().unwrap();
        assert!(play.bench_turn(-1) && play.game.in_store(lamps) && play.bench_on("kit-lamps"));
        assert!(play.bench_turn(-1) && play.bench_loose() == Some(play.game.items[lamps].pos));
        assert!(play.bench_turn(-1) && play.game.in_store(lamps));
        assert!(play.bench_turn(1) && !play.game.in_store(lamps));
    }

    #[test]
    fn a_part_is_picked_from_the_list_bought_and_put_away_with_the_pointer() {
        let mut play = bench();
        play.toggle_bench();
        for hall in [0, 1] {
            let hall = play.game.world.plots.halls[hall];
            play.game.place_rover(hall.centre, hall.yaw);
            settle(&mut play.game);
            play.toggle_bench();
            let list = play.bench_list();
            assert!(list.len() > 4 && list.iter().all(|(i, at)| play.game.in_store(*i) && at.y.abs() < 0.48), "{list:?}");
            play.toggle_bench();
        }
        play.toggle_bench();
        play.game.stores.credit = 500;
        let row = |play: &Play, i: usize| play.bench_list().into_iter().find(|(k, _)| *k == i).map(|(_, at)| at);
        let (motors, at) = play.bench_list().into_iter().find(|(i, _)| play.game.items[*i].tag == "kit-motors").unwrap();
        play.bench_point(at);
        assert_eq!(play.bench_listed(), Some(motors));
        play.bench_click();
        assert_eq!(play.bench_part(), Some(motors));
        if play.game.in_store(motors) {
            assert!(play.bench_turn(1));
        }
        assert!(!play.game.in_store(motors) && play.game.owing(motors).is_none() && play.game.stores.credit < 500);
        // Off again it is the driver's own, and in the list as that.
        play.bench_choose(motors);
        assert!(play.bench_turn(-1) && play.game.in_store(motors) && row(&play, motors).is_some());
        let credit = play.game.stores.credit;
        play.bench_point(row(&play, motors).unwrap());
        play.bench_click();
        play.bench_click();
        assert!(play.game.in_store(motors));
        play.bench_click();
        play.bench_point(Vec2::new(0.65, 0.4));
        play.bench_click();
        assert!(row(&play, motors).is_none() && play.bench_loose().is_some());
        assert_eq!(play.game.stores.credit, credit);
    }

    #[test]
    fn the_keys_turn_settings_in_the_low_view_and_move_parts_in_the_others() {
        let mut play = bench();
        play.hand.angle = Angle::Wheels;
        assert!(play.bench_part().is_none() && play.bench_turn(1) && play.game.setup.ride == 1);
        play.hand.angle = Angle::Lid;
        go_to(&mut play, "kit-crane");
        let crane = play.bench_part().unwrap();
        assert!(!play.bench_turn(1), "it is on already");
        assert!(play.bench_turn(-1) && play.game.spot_of(crane) == Spot::Ground);
        assert!(play.bench_turn(1) && play.game.spot_of(crane) == Spot::At(CRANE_HOME));
        // Back from the first is the last.
        play.bench = Some(0);
        play.bench_step(-1);
        assert_eq!(play.bench, Some(play.bench_rows() - 1));
    }
}
