// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Holding the map: where on it the player is looking, and the stops they
//! pencil in. What is written on it is the island's to keep
//! (`tango_core::atlas`). No drawing here.

use crate::Play;
use crate::binds::{Act, Held};
use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use tango_core::atlas::STOPS;
use tango_core::game::Game;
use tango_core::world::{WORLD_D, WORLD_W, World};

/// How much taller than it is the land is drawn, so that hills read as hills.
pub const TALLER: f32 = 1.6;
/// From top to bottom of the lens, radians: a long one, that keeps things
/// nearly the size a flat map would.
pub const FOV: f32 = 0.42;
/// How much of the land there is from top to bottom of the view, m.
const CLOSEST: f32 = 90.0;
const WIDEST: f32 = 4600.0;
/// How near a mark the pointer counts as on it, in pixels of a window 900 high.
const NEAR: f32 = 16.0;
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
        (1.22 - 0.42 * near + self.tilt).clamp(0.5, 1.45)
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
    /// Spread out, over everything. The island waits while it is read.
    pub open: bool,
    /// Folded small, in the corner while driving.
    pub folded: bool,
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
}

impl Default for Chart {
    fn default() -> Self {
        let to = Pose { centre: tango_core::island::START, height: 0.0, span: 1500.0, yaw: 0.0, tilt: 0.0 };
        Chart { open: false, folded: false, pointer: None, glass: Vec2::new(1440.0, 900.0), by_pad: false, to, now: to, held: None }
    }
}

/// What the player's hands are doing this frame.
pub struct Hands<'a> {
    pub on: Held<'a>,
    pub turn: Vec2,
    pub scroll: f32,
    /// Where on the glass the mouse is, from -1 to 1 across and up.
    pub cursor: Option<Vec2>,
    pub dt: f32,
}

impl Chart {
    /// Spread it out round the rover and wherever it is off to.
    pub fn unfold(&mut self, game: &Game) {
        self.open = true;
        (self.held, self.pointer) = (None, None);
        let rover = game.rover.pos.xz();
        let (lo, hi) = game.atlas.stops.iter().fold((rover, rover), |(lo, hi), s| (lo.min(*s), hi.max(*s)));
        let size = (hi - lo) * 1.5;
        self.look_at(&game.world, (lo + hi) * 0.5, self.to.span.max(size.y).max(size.x / self.aspect()));
        // It comes in from a little further off.
        self.now = Pose { span: (self.to.span * 1.3).min(WIDEST), ..self.to };
    }

    pub fn put_away(&mut self) {
        self.open = false;
        self.held = None;
    }

    pub fn look_at(&mut self, world: &World, centre: Vec2, span: f32) {
        self.to = Pose { centre, span: span.clamp(CLOSEST, WIDEST), ..self.to };
        self.keep_to_the_land(world);
    }

    pub fn now(&self) -> Pose {
        self.now
    }

    fn aspect(&self) -> f32 {
        self.glass.x / self.glass.y
    }

    /// What the folded map shows: the country round the rover.
    pub fn corner(&self, world: &World, rover: Vec2) -> Pose {
        Pose { centre: rover, height: lie(world, rover), span: (self.to.span * 0.4).clamp(260.0, 900.0), ..self.to }
    }

    /// Where on the land the pointer is.
    fn pointed(&self, world: &World) -> Vec2 {
        self.now.under(world, self.pointer.unwrap_or_default(), self.aspect())
    }

    /// Pencil a stop in where the player points, or rub out the one there.
    fn mark(&self, game: &mut Game) {
        // Crosses are drawn above the relief at a fixed pixel size. Pick
        // the closest one on screen, even on a steep or foreshortened hill.
        let eye = self.now.eye();
        let half = 450.0;
        let pointer = self.pointer.unwrap_or_default() * Vec2::new(self.aspect(), 1.0) * half;
        let focal = half / (FOV * 0.5).tan();
        let distance = |p| {
            let local = eye.rotation.inverse() * (super::sheet::on_the_map(&game.world, p) - eye.translation);
            if local.z >= 0.0 {
                return f32::INFINITY;
            }
            (local.truncate() * (focal / -local.z)).distance(pointer)
        };
        let stops = &mut game.atlas.stops;
        let nearest = stops.iter().enumerate().map(|(i, &p)| (i, distance(p))).min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((k, _)) = nearest.filter(|&(_, d)| d < NEAR) {
            stops.remove(k);
        } else if stops.len() < STOPS {
            // Only snap to rings that are on the sheet at this scale.
            let on = game.world.places.iter().map(|p| p.pos)
                .filter(|&p| self.now.metres() < super::margin::ring_limit(p))
                .map(|p| (p, distance(p)))
                .filter(|&(_, d)| d < NEAR)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let at = on.map_or_else(|| self.pointed(&game.world), |(p, _)| p);
            stops.push(at.clamp(Vec2::ZERO, Vec2::new(WORLD_W, WORLD_D)));
        }
    }

    fn keep_to_the_land(&mut self, world: &World) {
        self.to.centre = self.to.centre.clamp(Vec2::splat(600.0), Vec2::new(WORLD_W, WORLD_D) - 500.0);
        self.to.height = lie(world, self.to.centre);
    }

    /// Slide the map until this spot is under that point of the glass. The
    /// view rides over the hills as it goes, so it takes a few goes.
    fn pin(&mut self, world: &World, spot: Vec2, glass: Vec2) {
        for _ in 0..5 {
            self.to.centre += spot - self.to.under(world, glass, self.aspect());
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
        now.yaw += tango_core::chase::wrap(to.yaw - now.yaw) * ease;
        now.tilt += (to.tilt - now.tilt) * ease;
    }
}

/// The map is spread out and the hands are on it.
pub fn hands(play: &mut Play, h: Hands) {
    let on = h.on;
    let (game, chart) = (&mut play.game, &mut play.chart);
    let world = game.world.clone();

    let keyed = Vec2::new(on.axis(Act::Right, Act::Left), on.axis(Act::Back, Act::Ahead));
    let stick = on.pad.walk();
    let button = [Act::Nearer, Act::Further, Act::Mark].into_iter().any(|act| on.pad_down(act));
    if stick != Vec2::ZERO || on.pad.look() != Vec2::ZERO || button {
        (chart.by_pad, chart.pointer) = (true, None);
    } else if h.turn != Vec2::ZERO || h.scroll != 0.0 || on.mouse.get_pressed().next().is_some() {
        (chart.by_pad, chart.pointer) = (false, h.cursor);
    } else if keyed != Vec2::ZERO {
        chart.by_pad = false;
    }

    // Slide it about, up the page being up whichever way it is turned.
    let go = (keyed + stick).clamp_length_max(1.0) * chart.to.span * 0.95 * h.dt;
    chart.to.centre += Vec2::from_angle(chart.to.yaw).rotate(go);

    // Closer and further, about whatever is pointed at.
    let closer = h.scroll * 0.16 + on.axis(Act::Nearer, Act::Further) * 1.7 * h.dt;
    if closer != 0.0 {
        let was = if h.scroll != 0.0 {
            chart.pointed(&world)
        } else {
            chart.to.under(&world, chart.pointer.unwrap_or_default(), chart.aspect())
        };
        chart.to.span = (chart.to.span * (-closer).exp()).clamp(CLOSEST, WIDEST);
        chart.pin(&world, was, chart.pointer.unwrap_or_default());
    }

    // Turn and tip it.
    let mut turn = on.pad.look() * Vec2::new(1.9, 1.1) * h.dt;
    if on.mouse.any_pressed([MouseButton::Right, MouseButton::Middle]) {
        turn += h.turn * Vec2::new(0.005, 0.004);
    }
    chart.to.yaw = tango_core::chase::wrap(chart.to.yaw + turn.x);
    chart.to.tilt = (chart.to.tilt + turn.y).clamp(-0.7, 0.5);
    if on.tapped(Act::North) {
        (chart.to.yaw, chart.to.tilt) = (0.0, 0.0);
    }

    // Drag it, or click to pencil a stop in.
    let glass = chart.pointer.unwrap_or_default();
    if on.mouse.just_pressed(MouseButton::Left) {
        // Catch the sheet where it is on press. It must not slide out
        // from under a click while we wait to distinguish it from a drag.
        chart.to = chart.now;
        chart.held = Some((chart.pointed(&world), glass, false));
    }
    let mut click = on.tapped(Act::Mark);
    if let Some((spot, from, dragged)) = chart.held {
        let dragged = dragged || ((glass - from) * chart.glass * 0.5).length() > DRAG;
        if on.mouse.pressed(MouseButton::Left) {
            if dragged {
                chart.pin(&world, spot, glass);
                // It is under the hand, not catching up with it.
                (chart.now.centre, chart.now.height) = (chart.to.centre, chart.to.height);
            }
            chart.held = Some((spot, from, dragged));
        } else {
            chart.held = None;
            click |= !dragged;
        }
    }
    if chart.held.is_none() || chart.to.centre != chart.now.centre {
        chart.keep_to_the_land(&world);
    }
    if click {
        chart.mark(game);
    }
    if on.tapped(Act::Rub) {
        game.atlas.stops.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::island;

    #[test]
    fn what_is_under_the_middle_is_what_is_being_looked_at() {
        let play = Play::fresh();
        let world = &play.game.world;
        let mut chart = Chart::default();
        for (at, span) in [(Vec2::new(2600.0, 2400.0), 300.0), (Vec2::new(2300.0, 1500.0), 1200.0), (Vec2::new(2643.0, 2560.0), 120.0)] {
            chart.look_at(world, at, span);
            chart.settle(2.0);
            let hit = chart.pointed(world);
            assert!(hit.distance(at) < span * 0.01, "{hit} and not {at}");
        }
    }

    /// The mouse alone, at this point of the glass.
    fn mouse(play: &mut Play, buttons: &ButtonInput<MouseButton>, scroll: f32, at: Vec2) {
        let (binds, keys, pad) = (play.menu.binds, ButtonInput::default(), crate::pad::Pad::default());
        let on = Held { binds: &binds, keys: &keys, mouse: buttons, pad: &pad, place: crate::binds::MAP };
        hands(play, Hands { on, turn: Vec2::ONE, scroll, cursor: Some(at), dt: 1.0 / 60.0 });
    }

    #[test]
    fn the_land_stays_under_the_mouse() {
        let mut play = Play::fresh();
        let world = play.game.world.clone();
        let mut buttons = ButtonInput::default();
        for (middle, span) in [(Vec2::new(2600.0, 2400.0), 500.0), (Vec2::new(2450.0, 1500.0), 1400.0)] {
            play.chart.look_at(&world, middle, span);
            play.chart.settle(2.0);
            let (from, to) = (Vec2::new(0.3, -0.25), Vec2::new(-0.2, 0.2));
            mouse(&mut play, &buttons, 0.0, from);
            let spot = play.chart.pointed(&world);
            mouse(&mut play, &buttons, 2.0, from);
            play.chart.settle(2.0);
            let off = play.chart.pointed(&world).distance(spot);
            assert!(play.chart.to.span < span * 0.8 && off < span * 0.02, "zoomed, it is {off} m off");
            buttons.press(MouseButton::Left);
            mouse(&mut play, &buttons, 0.0, from);
            buttons.clear();
            mouse(&mut play, &buttons, 0.0, to);
            let off = play.chart.pointed(&world).distance(spot);
            assert!(off < span * 0.02, "dragged, it is {off} m off");
            buttons.release(MouseButton::Left);
            mouse(&mut play, &buttons, 0.0, to);
            buttons.clear();
            assert!(play.game.atlas.stops.is_empty(), "a drag is not a click");
        }
    }

    #[test]
    fn catching_the_map_mid_zoom_marks_the_visible_spot() {
        let mut play = Play::fresh();
        play.chart.unfold(&play.game);
        let mut buttons = ButtonInput::default();
        let at = Vec2::new(0.37, -0.26);
        mouse(&mut play, &buttons, 6.0, at);
        play.chart.settle(0.04);
        let spot = play.chart.pointed(&play.game.world);
        buttons.press(MouseButton::Left);
        mouse(&mut play, &buttons, 0.0, at);
        play.chart.settle(0.1);
        buttons.release(MouseButton::Left);
        buttons.clear_just_pressed(MouseButton::Left);
        mouse(&mut play, &buttons, 0.0, at);
        let error = play.game.atlas.stops[0].distance(spot);
        assert!(error < 1.0, "click missed by {error} m");
    }

    #[test]
    fn rubbing_out_a_cluster_takes_the_cross_under_the_pointer_first() {
        let mut play = Play::fresh();
        let (game, chart) = (&mut play.game, &mut play.chart);
        let centre = island::village().1 + Vec2::X * 8.0;
        chart.look_at(&game.world, centre, 1800.0);
        chart.settle(2.0);
        // Individual rings are hidden at this scale.
        chart.mark(game);
        assert!(game.atlas.stops[0].distance(centre) < 1.0);
        let beside = centre + Vec2::X * 18.0;
        game.atlas.stops.insert(0, beside);
        chart.mark(game);
        assert_eq!(game.atlas.stops, [beside]);
    }

    #[test]
    fn a_stop_goes_in_and_comes_out_where_it_is_pointed() {
        let mut play = Play::fresh();
        let world = play.game.world.clone();
        let (game, chart) = (&mut play.game, &mut play.chart);
        // Close to a place it is the place that is meant.
        let top = world.places[world.place_named(island::SHOULDER).unwrap()].pos;
        chart.look_at(&world, top + 3.0, 300.0);
        chart.settle(2.0);
        chart.mark(game);
        assert_eq!(game.atlas.stops, [top]);
        chart.mark(game);
        assert!(game.atlas.stops.is_empty(), "and out again");
    }
}
