// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Holding the map: where on it the player is looking, and the flags they
//! have put in it. No drawing here.

use crate::Play;
use crate::pad::{Btn, Pad};
use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use tango_core::journey::Journey;
use tango_core::world::{WORLD_D, WORLD_W, World};

/// How much taller than it is the land is drawn, so that hills read as hills.
pub const TALLER: f32 = 1.3;
/// From top to bottom of the lens, radians: a long one, that keeps things
/// nearly the size a flat map would.
pub const FOV: f32 = 0.42;
/// How much of the land there is from top to bottom of the view, m.
const CLOSEST: f32 = 90.0;
const WIDEST: f32 = 4600.0;
/// The most flags in one journey.
const FLAGS: usize = 12;
/// How near a flag or a place the pointer counts as on it, in pixels of a
/// window 900 high.
const NEAR: f32 = 15.0;
/// Moved this far with the button down it is a drag and not a click, pixels.
const DRAG: f32 = 5.0;

/// How a map is being looked at.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose {
    pub centre: Vec2,
    pub height: f32,
    pub span: f32,
    /// Which way is up the page, clockwise from north.
    pub yaw: f32,
    /// How much more it is tipped than usual.
    tilt: f32,
}

impl Pose {
    /// How far down the eye looks: nearly straight from high up, and lower
    /// the closer it comes.
    fn pitch(&self) -> f32 {
        let near = 1.0 - ((self.span / 150.0).ln() / (2400.0f32 / 150.0).ln()).clamp(0.0, 1.0);
        (1.36 - 0.52 * near + self.tilt).clamp(0.5, 1.45)
    }

    pub fn eye(&self) -> Transform {
        let (up, out) = self.pitch().sin_cos();
        let back = Vec3::new(-self.yaw.sin() * out, up, self.yaw.cos() * out);
        let focus = Vec3::new(self.centre.x, self.height * TALLER, self.centre.y);
        Transform::from_translation(focus + back * self.away()).looking_at(focus, Vec3::Y)
    }

    /// How far off the eye is, m.
    pub fn away(&self) -> f32 {
        self.span * 0.5 / (FOV * 0.5).tan()
    }

    /// Metres to a pixel of a window 900 high.
    pub fn metres(&self) -> f32 {
        self.span / 900.0
    }

    /// Where on the land a point of the glass is, from -1 to 1 across and up.
    fn under(&self, world: &World, glass: Vec2, aspect: f32) -> Vec2 {
        let eye = self.eye();
        let t = (FOV * 0.5).tan();
        let way = (eye.rotation * Vec3::new(glass.x * t * aspect, glass.y * t, -1.0)).normalize();
        let over = |far: f32| {
            let p = eye.translation + way * far;
            p.y - lie(world, p.xz()) * TALLER
        };
        // Step out to the first of the land, and then close in on it.
        let far = self.away() * 3.0;
        let steps = 240;
        let hit = (1..=steps).map(|k| far * k as f32 / steps as f32).find(|&d| over(d) <= 0.0).unwrap_or(far);
        let (mut a, mut b) = (hit - far / steps as f32, hit);
        for _ in 0..14 {
            let mid = (a + b) * 0.5;
            if over(mid) > 0.0 { a = mid } else { b = mid }
        }
        (eye.translation + way * b).xz()
    }
}

/// How high the map has the land: the sea is flat.
pub fn lie(world: &World, p: Vec2) -> f32 {
    let p = p.clamp(Vec2::ZERO, Vec2::new(WORLD_W, WORLD_D));
    // Over a lake, the top of the water.
    world.landform(p.x, p.y).max(world.lake_at(p.x, p.y).map_or(0.0, |l| l.level))
}

pub struct Chart {
    /// Spread out, over everything.
    pub open: bool,
    /// Folded small, in the corner while driving.
    pub folded: bool,
    /// Shows where the rover is. Off, the player goes by the land.
    pub finds_rover: bool,
    pub stops: Vec<Vec2>,
    pub way: Journey,
    /// Counts up whenever the journey changes.
    pub edition: u32,
    /// Where on the glass the mouse is. Without one the middle does.
    pub pointer: Option<Vec2>,
    /// How big the glass is, in pixels.
    pub glass: Vec2,
    /// The last thing the player used was a controller.
    pub by_pad: bool,
    to: Pose,
    now: Pose,
    /// The button is down: where on the land, and on the glass, it went
    /// down, and whether it has moved since.
    held: Option<(Vec2, Vec2, bool)>,
    /// All of the land, corner to corner.
    land: (Vec2, Vec2),
}

/// What the player's hands are doing this frame.
pub struct Hands<'a> {
    pub keys: &'a ButtonInput<KeyCode>,
    pub mouse: &'a ButtonInput<MouseButton>,
    pub pad: &'a Pad,
    pub turn: Vec2,
    pub scroll: f32,
    /// Where on the glass the mouse is, from -1 to 1 across and up.
    pub cursor: Option<Vec2>,
    pub dt: f32,
}

impl Chart {
    pub fn of(world: &World) -> Chart {
        const EVERY: usize = 64;
        let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for x in (0..WORLD_W as usize).step_by(EVERY) {
            for z in (0..WORLD_D as usize).step_by(EVERY) {
                let p = Vec2::new(x as f32, z as f32);
                if lie(world, p) > 0.5 {
                    (lo, hi) = (lo.min(p), hi.max(p));
                }
            }
        }
        if lo.x > hi.x {
            (lo, hi) = (Vec2::ZERO, Vec2::new(WORLD_W, WORLD_D));
        }
        let size = hi - lo;
        let to = Pose { centre: (lo + hi) * 0.5, height: 0.0, span: (size.y.max(size.x / 1.6) * 1.16).min(WIDEST), yaw: 0.0, tilt: 0.0 };
        Chart { open: false, folded: false, finds_rover: false, stops: Vec::new(), way: Journey::default(), edition: 0, pointer: None, glass: Vec2::new(1440.0, 900.0), by_pad: false, to, now: to, held: None, land: (lo, hi) }
    }

    pub fn unfold(&mut self, open: bool) {
        self.open = open;
        (self.held, self.pointer) = (None, None);
        if open {
            // It is spread out from a little further off.
            self.now = Pose { span: self.to.span * 1.3, ..self.to };
        }
    }

    pub fn look_at(&mut self, world: &World, centre: Vec2, span: f32) {
        self.to = Pose { centre, height: lie(world, centre), span: span.clamp(CLOSEST, WIDEST), ..self.to };
        self.keep_to_the_land(world);
    }

    pub fn now(&self) -> Pose {
        self.now
    }

    /// What the folded map shows: about where the open one was left, or
    /// round the rover if it is found.
    pub fn corner(&self, world: &World, rover: Vec2) -> Pose {
        let centre = if self.finds_rover { rover } else { self.to.centre };
        Pose { centre, height: lie(world, centre), span: (self.to.span * 0.6).clamp(260.0, 1400.0), ..self.to }
    }

    pub fn plan(&mut self, world: &World, stops: Vec<Vec2>) {
        self.stops = stops;
        self.way = Journey::through(world, &self.stops);
        self.edition += 1;
    }

    /// Where on the land the pointer is.
    pub fn pointed(&self, world: &World, aspect: f32) -> Vec2 {
        self.to.under(world, self.pointer.unwrap_or_default(), aspect)
    }

    /// The place being pointed at, if there is one.
    pub fn place(&self, world: &World, aspect: f32) -> Option<usize> {
        let at = self.pointed(world, aspect);
        let near = |k: &usize| world.places[*k].pos.distance(at);
        (0..world.places.len()).min_by(|a, b| near(a).total_cmp(&near(b))).filter(|k| near(k) < NEAR * 1.4 * self.to.metres())
    }

    /// Put a flag in where the player points, or take out the one there.
    fn flag(&mut self, world: &World, rover: Vec2, aspect: f32) {
        let at = self.pointed(world, aspect);
        let close = NEAR * self.to.metres();
        let mut stops = std::mem::take(&mut self.stops);
        if let Some(k) = stops.iter().position(|s| s.distance(at) < close) {
            stops.remove(k);
        } else if stops.len() < FLAGS {
            // A found rover is where any journey starts.
            if stops.is_empty() && self.finds_rover {
                stops.push(rover);
            }
            stops.push(self.place(world, aspect).map_or(at, |k| world.places[k].pos).clamp(Vec2::ZERO, Vec2::new(WORLD_W, WORLD_D)));
        }
        self.plan(world, stops);
    }

    fn keep_to_the_land(&mut self, world: &World) {
        self.to.centre = self.to.centre.clamp(self.land.0, self.land.1);
        self.to.height = lie(world, self.to.centre);
    }

    /// Slide the map until this spot is under that point of the glass. The
    /// view rides over the hills as it goes, so it takes a few goes.
    fn pin(&mut self, world: &World, spot: Vec2, glass: Vec2, aspect: f32) {
        for _ in 0..5 {
            self.to.centre += spot - self.to.under(world, glass, aspect);
            self.keep_to_the_land(world);
        }
    }

    /// Everything moves to where it is wanted, quickly and without a jerk.
    pub fn settle(&mut self, dt: f32) {
        let ease = 1.0 - (-13.0 * dt).exp();
        let (now, to) = (&mut self.now, self.to);
        now.centre = now.centre.lerp(to.centre, ease);
        now.height += (to.height - now.height) * ease;
        now.span *= (to.span / now.span).powf(ease);
        now.yaw += crate::camera::wrap(to.yaw - now.yaw) * ease;
        now.tilt += (to.tilt - now.tilt) * ease;
    }
}

/// The map is spread out and the hands are on it.
pub fn hands(play: &mut Play, h: Hands) {
    use KeyCode::*;
    let world = play.game.world.clone();
    let rover = play.game.rover.pos.xz();
    let chart = &mut play.chart;
    let aspect = chart.glass.x / chart.glass.y;
    let axis = |plus: bool, minus: bool| f32::from(plus) - f32::from(minus);
    let tapped = |key, button| h.keys.just_pressed(key) || h.pad.tapped(button);

    let keyed = Vec2::new(
        axis(h.keys.any_pressed([KeyD, ArrowRight]), h.keys.any_pressed([KeyA, ArrowLeft])),
        axis(h.keys.any_pressed([KeyS, ArrowDown]), h.keys.any_pressed([KeyW, ArrowUp])),
    );
    let stick = h.pad.walk();
    if stick != Vec2::ZERO || h.pad.look() != Vec2::ZERO || h.pad.pedals() != 0.0 || h.pad.tapped(Btn::A) {
        (chart.by_pad, chart.pointer) = (true, None);
    } else if h.turn != Vec2::ZERO || h.mouse.get_pressed().next().is_some() {
        (chart.by_pad, chart.pointer) = (false, h.cursor);
    } else if keyed != Vec2::ZERO {
        chart.by_pad = false;
    }

    // Slide it about, up the page being up whichever way it is turned.
    let go = (keyed + stick).clamp_length_max(1.0) * chart.to.span * 0.95 * h.dt;
    chart.to.centre += Vec2::from_angle(chart.to.yaw).rotate(go);

    // Closer and further, about whatever is pointed at.
    let closer = h.scroll * 0.16 + (h.pad.pedals() + axis(h.keys.pressed(KeyE), h.keys.pressed(KeyQ))) * 1.7 * h.dt;
    if closer != 0.0 {
        let glass = chart.pointer.unwrap_or_default();
        let was = chart.to.under(&world, glass, aspect);
        chart.to.span = (chart.to.span * (-closer).exp()).clamp(CLOSEST, WIDEST);
        chart.pin(&world, was, glass, aspect);
    }

    // Turn and tip it.
    let mut turn = h.pad.look() * Vec2::new(1.9, 1.1) * h.dt;
    if h.mouse.any_pressed([MouseButton::Right, MouseButton::Middle]) {
        turn += h.turn * Vec2::new(0.005, 0.004);
    }
    chart.to.yaw = crate::camera::wrap(chart.to.yaw + turn.x);
    chart.to.tilt = (chart.to.tilt + turn.y).clamp(-0.8, 0.5);
    if tapped(KeyN, Btn::R3) {
        (chart.to.yaw, chart.to.tilt) = (0.0, 0.0);
    }

    // Drag it, or click to put a flag in.
    let glass = chart.pointer.unwrap_or_default();
    if h.mouse.just_pressed(MouseButton::Left) {
        chart.held = Some((chart.to.under(&world, glass, aspect), glass, false));
    }
    let mut click = h.keys.any_just_pressed([Space, Enter]) || h.pad.tapped(Btn::A);
    if let Some((spot, from, dragged)) = chart.held {
        let dragged = dragged || ((glass - from) * chart.glass * 0.5).length() > DRAG;
        if h.mouse.pressed(MouseButton::Left) {
            if dragged {
                chart.pin(&world, spot, glass, aspect);
                // It is under the hand, not catching up with it.
                (chart.now.centre, chart.now.height) = (chart.to.centre, chart.to.height);
            }
            chart.held = Some((spot, from, dragged));
        } else {
            chart.held = None;
            click |= !dragged;
        }
    }
    if click {
        chart.flag(&world, rover, aspect);
    }
    if h.keys.any_just_pressed([KeyX, Backspace]) || h.pad.tapped(Btn::X) {
        let mut stops = std::mem::take(&mut chart.stops);
        stops.pop();
        chart.plan(&world, stops);
    }
    if tapped(KeyG, Btn::Up) {
        chart.finds_rover = !chart.finds_rover;
        if chart.finds_rover {
            chart.to.centre = rover;
        }
    }
    chart.keep_to_the_land(&world);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chart() -> (World, Chart) {
        let world = World::new(42);
        let chart = Chart::of(&world);
        (world, chart)
    }

    #[test]
    fn what_is_under_the_middle_is_what_is_being_looked_at() {
        let (world, mut chart) = chart();
        for (at, span) in [(Vec2::new(2600.0, 2400.0), 300.0), (Vec2::new(2300.0, 1500.0), 1200.0), (Vec2::new(2643.0, 2560.0), 120.0)] {
            chart.look_at(&world, at, span);
            let hit = chart.pointed(&world, 1.6);
            assert!(hit.distance(at) < span * 0.01, "{hit} and not {at}");
        }
    }

    /// The mouse alone, at this point of the glass.
    fn mouse(play: &mut Play, buttons: &ButtonInput<MouseButton>, scroll: f32, at: Vec2) {
        let (keys, pad) = (ButtonInput::default(), Pad::default());
        hands(play, Hands { keys: &keys, mouse: buttons, pad: &pad, turn: Vec2::ONE, scroll, cursor: Some(at), dt: 1.0 / 60.0 });
    }

    #[test]
    fn the_land_stays_under_the_mouse() {
        let mut play = Play::fresh(42);
        let world = play.game.world.clone();
        let mut buttons = ButtonInput::default();
        for (middle, span) in [(Vec2::new(2600.0, 2400.0), 500.0), (Vec2::new(2450.0, 1500.0), 1400.0)] {
            play.chart.look_at(&world, middle, span);
            let (from, to) = (Vec2::new(0.3, -0.25), Vec2::new(-0.2, 0.2));
            mouse(&mut play, &buttons, 0.0, from);
            let spot = play.chart.pointed(&world, 1.6);
            mouse(&mut play, &buttons, 2.0, from);
            let off = play.chart.pointed(&world, 1.6).distance(spot);
            assert!(play.chart.to.span < span * 0.8 && off < span * 0.02, "zoomed, it is {off} m off");
            buttons.press(MouseButton::Left);
            mouse(&mut play, &buttons, 0.0, from);
            buttons.clear();
            mouse(&mut play, &buttons, 0.0, to);
            let off = play.chart.pointed(&world, 1.6).distance(spot);
            assert!(off < span * 0.02, "dragged, it is {off} m off");
            buttons.release(MouseButton::Left);
            mouse(&mut play, &buttons, 0.0, to);
            buttons.clear();
            assert!(play.chart.stops.is_empty(), "a drag is not a click");
        }
    }

    #[test]
    fn a_flag_goes_in_and_comes_out_where_it_is_pointed() {
        let (world, mut chart) = chart();
        let home = tango_core::island::START;
        chart.look_at(&world, Vec2::new(2760.0, 2360.0), 300.0);
        chart.flag(&world, home, 1.6);
        assert_eq!(chart.stops.len(), 1, "nobody says where the rover is");
        // Close to a place it is the place that is meant.
        let top = world.places[world.place_named(tango_core::island::SHOULDER).unwrap()].pos;
        chart.look_at(&world, top + 3.0, 300.0);
        chart.flag(&world, home, 1.6);
        assert_eq!(chart.stops[1], top);
        assert!(chart.way.metres > 150.0 && chart.way.up > 5.0);
        chart.flag(&world, home, 1.6);
        assert!(chart.stops.len() == 1 && chart.way.steps.is_empty(), "and out again");
        chart.plan(&world, Vec::new());
        chart.finds_rover = true;
        chart.flag(&world, home, 1.6);
        assert_eq!(chart.stops, [home, top]);
    }
}
