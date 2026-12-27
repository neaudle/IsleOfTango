//! A haul on the lane, where it can be seen.
//!
//! When a shift's work is to take what a workplace has gathered to the
//! room that keeps it, the island walks it (`sim_core`
//! `start_walked_haul`): one load, one pair of legs, the real lane. This
//! is what that looks like. Salt goes in a tied sack over one shoulder
//! with a paw up to steady it; reclaimed steel is a wired bundle of bar
//! and pipe longer than its carrier; rope is a coil with an arm through
//! it; cloth is a bolt on the shoulder; paper, parts and lichen go in
//! both arms. What a cart carries goes in the workshop's hand cart, which
//! is pushed by its bar, pivots on its axle to wherever the two hands
//! are, and comes home empty behind the same person.
//!
//! Nothing here decides anything. Who carries what, how much and where to
//! are the island's; the picture only hangs the load on the body that has
//! it and bends that body to it.
use crate::bridge::*;
use crate::labour::{self, Acted};
use bevy::prelude::*;
use sim_core::Act;
use std::collections::HashMap;
use std::sync::Mutex;

/// How a load is borne.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bearing {
    /// Slumped over the right shoulder.
    Sack,
    /// A long bundle on the right shoulder, its front end a little down.
    Long,
    /// A coil with the right arm through it.
    Coil,
    /// In both arms against the chest.
    Arms,
    /// In the hand cart.
    Cart,
}

/// What is drawn for one material.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    bearing: Bearing,
    model: &'static str,
    /// Metres from the steadying hand (or the middle of two) to the
    /// model's origin, in the carrier's frame.
    seat: Vec3,
    /// How wide apart the two hands are on an armful, in arm lengths.
    grip: f32,
}

const SACK: &str = "models/tango/loads/load_sack.glb#Scene0";
const BARS: &str = "models/tango/loads/load_bars.glb#Scene0";
const COIL: &str = "models/tango/loads/load_coil.glb#Scene0";
const BOLT: &str = "models/tango/loads/load_bolt.glb#Scene0";
const REAM: &str = "models/tango/loads/load_ream.glb#Scene0";
const CRATE: &str = "models/tango/loads/load_crate.glb#Scene0";
const BASKET: &str = "models/tango/loads/load_basket.glb#Scene0";
const CART: &str = "models/tango/loads/hand_cart.glb#Scene0";
const WHEEL: &str = "models/tango/loads/cart_wheel.glb#Scene0";
const STONE: &str = "models/tango/loads/cart_stone.glb#Scene0";

/// The cart: its wheel, how far out each wheel sits, where the push bar
/// is from the axle (up, and behind), and the bed's floor above the axle.
const WHEEL_R: f32 = 0.34;
const TRACK: f32 = 0.43;
const BAR_UP: f32 = 0.52;
const BAR_BACK: f32 = 1.08;
const BED: Vec3 = Vec3::new(0., 0.132, 0.06);
/// How long an empty cart is kept with whoever took it out, island minutes.
const BRING_BACK: u64 = 90;

fn look(key: &str) -> Look {
    let shoulder = |bearing, model, drop: f32| Look {
        bearing,
        model,
        seat: Vec3::new(-0.02, -drop, -0.08),
        grip: 0.,
    };
    let arms = |model, grip: f32| Look {
        bearing: Bearing::Arms,
        model,
        seat: Vec3::new(0., 0.07, 0.04),
        grip,
    };
    match key {
        "sea-salt" => shoulder(Bearing::Sack, SACK, 0.24),
        "reclaimed-steel" => shoulder(Bearing::Long, BARS, 0.1),
        "sailcloth" | "bandage-linen" => shoulder(Bearing::Long, BOLT, 0.17),
        "tarred-rope" | "salvaged-cable" => shoulder(Bearing::Coil, COIL, 0.2),
        "paper-stock" => arms(REAM, 0.3),
        "medicinal-lichen" | "wild-berries" | "shellfish" => arms(BASKET, 0.34),
        _ => arms(CRATE, 0.38),
    }
}

/// What one resident has out on the lane.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Out {
    look: Look,
    /// A cart, and whether anything is in it.
    cart: Option<bool>,
    kg: usize,
}

/// Carts on their way home empty: who has it, the room it belongs to and
/// the minute the load came off it.
static HOMING: Mutex<Option<HashMap<usize, (usize, u64)>>> = Mutex::new(None);

fn homing(i: usize) -> Option<(usize, u64)> {
    HOMING.lock().ok()?.as_ref()?.get(&i).copied()
}

fn out(feed: &Feed, i: usize) -> Option<Out> {
    let a = feed.view.poses.get(i)?;
    if let Some(h) = a.portage {
        let look = look(&feed.data.resources[h.resource].key);
        return Some(Out {
            look: if h.cart.is_some() { Look { bearing: Bearing::Cart, ..look } } else { look },
            cart: h.cart.map(|_| true),
            kg: h.kg,
        });
    }
    homing(i).map(|_| Out {
        look: Look { bearing: Bearing::Cart, model: CART, seat: Vec3::ZERO, grip: 0. },
        cart: Some(false),
        kg: 0,
    })
}

/// The back and arms of someone under a load or behind a cart.
pub fn body(feed: &Feed, i: usize) -> Option<Acted> {
    if crate::tumble::busy(feed, i) {
        return None;
    }
    let person = &feed.data.people[i];
    if person.machine.is_some()
        || crate::figure::resident_kind(&feed.data, person) == crate::figure::FigureKind::Dragon
    {
        return None;
    }
    let out = out(feed, i)?;
    let now = crate::tempo::seconds() as f32;
    // The load rides on each step, and the free arm swings for both.
    let step = (now * 5.2 + i as f32).sin();
    let weight = (out.kg as f32 / 12.).min(1.);
    let free = Vec3::new(-0.4, -0.93, 0.05 + 0.2 * step);
    Some(match out.look.bearing {
        Bearing::Sack | Bearing::Long => {
            // A paw up on it, the back a little bent away from the weight.
            labour::posed(0.05 + 0.08 * weight, -0.05 * weight, free, Vec3::new(0.3, 0.3 + 0.012 * step, 0.16))
        }
        Bearing::Coil => labour::posed(0.04, 0., free, Vec3::new(0.34, 0.26, 0.22)),
        Bearing::Arms => {
            let half = out.look.grip / 2. + 0.1;
            let lift = Vec3::Y * 0.012 * step;
            labour::posed(
                -0.06 * weight,
                0.,
                Vec3::new(-half, -0.7, 0.42) + lift,
                Vec3::new(half, -0.7, 0.42) - lift,
            )
        }
        Bearing::Cart => {
            // Both paws on the bar, leaning into it when there is stone aboard.
            let lean = if out.cart == Some(true) { 0.08 + 0.12 * (out.kg as f32 / 140.).min(1.) } else { 0.04 };
            labour::posed(lean, 0., Vec3::new(-0.42, -0.42, 0.5), Vec3::new(0.42, -0.42, 0.5))
        }
    })
}

/// What is going on, in a line for under the picture.
pub fn caption(feed: &Feed, i: usize) -> Option<String> {
    let d = &feed.data;
    let first = d.people[i].name.split_whitespace().next().unwrap_or("");
    if let Some(h) = feed.view.poses.get(i)?.portage {
        let (what, to) = (&d.resources[h.resource].name, d.rooms[h.to].spoken());
        return Some(match h.cart {
            Some(cart) => format!("{first} is wheeling {} kg of {what} to {to} in the {}.", h.kg, d.items[cart].name),
            None => format!("{first} is carrying {} kg of {what} to {to}.", h.kg),
        });
    }
    let (home, _) = homing(i)?;
    Some(format!("{first} is bringing the hand cart back to {}.", d.rooms[home].spoken()))
}

/// A drawn load, in the world beside whoever has it.
#[derive(Component)]
pub struct Load {
    person: usize,
    out: Out,
    /// Where the cart's axle was last frame, and how far its wheels have turned.
    last: Vec3,
    spin: f32,
}

impl Load {
    pub(crate) fn person(&self) -> usize {
        self.person
    }

    /// What kind of weight this is once its carrier loses their feet.
    pub(crate) fn dropped(&self) -> crate::dropped::Shape {
        use crate::dropped::Shape;
        match self.out.look.bearing {
            Bearing::Sack => Shape { centre: Vec3::new(0., 0.1, 0.), radius: 0.11, bounce: 0.03, drag: 11., stays: false },
            // Steel rings and skids; a bolt of cloth only thumps.
            Bearing::Long if self.out.look.model == BARS => {
                Shape { centre: Vec3::new(0., 0.04, 0.), radius: 0.05, bounce: 0.3, drag: 4.5, stays: false }
            }
            Bearing::Long => Shape { centre: Vec3::new(0., 0.085, 0.), radius: 0.085, bounce: 0.08, drag: 7., stays: false },
            // A coil lands on edge as often as not, and rolls.
            Bearing::Coil => Shape { centre: Vec3::ZERO, radius: 0.1, bounce: 0.15, drag: 2.2, stays: false },
            Bearing::Arms => Shape { centre: Vec3::ZERO, radius: 0.13, bounce: 0.2, drag: 5., stays: false },
            Bearing::Cart => Shape::HEAVY,
        }
    }
}

#[derive(Component)]
pub struct CartWheel;

#[derive(Component)]
pub struct CartCargo;

/// Hang each load on whoever has it, and roll each cart ahead of its bar.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn carry(
    mut commands: Commands,
    server: Res<AssetServer>,
    feed: Res<Feed>,
    figures: Query<(&crate::scene::Figure, &GlobalTransform)>,
    right: Query<(&crate::activity::Grip, &GlobalTransform)>,
    left: Query<(&crate::household_goods::LeftHouseholdGrip, &GlobalTransform)>,
    mut loads: Query<(Entity, &mut Load, &mut Transform, Option<&Children>), (Without<CartWheel>, Without<CartCargo>)>,
    mut wheels: Query<&mut Transform, (With<CartWheel>, Without<Load>, Without<CartCargo>)>,
    mut cargo: Query<&mut Visibility, With<CartCargo>>,
    mut before: Local<HashMap<usize, sim_core::WalkedHaul>>,
) {
    let poses = &feed.view.poses;
    let minute = feed.view.minute;
    // A cart whose load has just come off stays with whoever pushed it
    // until they are back where it lives.
    let now: HashMap<usize, sim_core::WalkedHaul> =
        poses.iter().enumerate().filter_map(|(i, a)| Some((i, a.portage?))).collect();
    if let Ok(mut homing) = HOMING.lock() {
        let homing = homing.get_or_insert_with(HashMap::new);
        for (i, h) in before.iter() {
            if h.cart.is_some() && !now.contains_key(i) && poses.get(*i).is_some_and(|a| a.room == h.to || a.target == h.to) {
                homing.insert(*i, (h.from, minute));
            }
        }
        homing.retain(|i, (home, since)| {
            poses.get(*i).is_some_and(|a| {
                !now.contains_key(i)
                    && minute >= *since
                    && minute < *since + BRING_BACK
                    && !(a.room == *home && a.act != Act::Travel)
                    && !matches!(a.act, Act::Sleep | Act::Eat)
            })
        });
    }
    *before = now;

    let wanted: HashMap<usize, Out> = (0..poses.len()).filter_map(|i| Some((i, out(&feed, i)?))).collect();
    if wanted.is_empty() && loads.is_empty() {
        return;
    }
    let frame = |i: usize| figures.iter().find(|(f, _)| f.0 == i).map(|(_, t)| t.compute_transform());
    let hand = |i: usize| right.iter().find(|(g, _)| g.0 == i).map(|(_, t)| t.translation());
    let other = |i: usize| left.iter().find(|(g, _)| g.0 == i).map(|(_, t)| t.translation());
    // Where the load is this frame, from the hands that have it.
    let place = |i: usize, out: &Out| -> Option<Transform> {
        let body = frame(i)?;
        let (at, turn, size) = (body.translation, body.rotation, body.scale.y.max(0.4));
        let ahead = (turn * Vec3::Z).with_y(0.).normalize_or(Vec3::Z);
        let yaw = Quat::from_rotation_y(ahead.x.atan2(ahead.z));
        let right_hand = hand(i).unwrap_or(at + yaw * Vec3::new(0.3, 1.5, 0.1) * size);
        let left_hand = other(i).unwrap_or(at + yaw * Vec3::new(-0.3, 0.9, 0.3) * size);
        let seat = yaw * out.look.seat;
        Some(match out.look.bearing {
            Bearing::Sack => Transform::from_translation(right_hand + seat).with_rotation(yaw * Quat::from_rotation_z(-0.1)),
            Bearing::Long => Transform::from_translation(right_hand + seat).with_rotation(yaw * Quat::from_rotation_x(0.1)),
            // On edge, the shoulder through the middle of it.
            Bearing::Coil => Transform::from_translation(right_hand + seat)
                .with_rotation(yaw * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2 - 0.2)),
            Bearing::Arms => {
                // An armful is held with the two hands this far apart;
                // anything wider is still between them.
                Transform::from_translation((right_hand + left_hand) / 2. + seat).with_rotation(yaw)
            }
            Bearing::Cart => {
                let bar = (right_hand + left_hand) / 2.;
                let reach = BAR_UP.hypot(BAR_BACK);
                // The axle is on the ground ahead of the bar, as far as
                // the shafts are long.
                let level = crate::ground_walker(&feed, bar + ahead * BAR_BACK).y + WHEEL_R;
                let rise = (bar.y - level).clamp(-reach * 0.9, reach * 0.9);
                let along = (reach * reach - rise * rise).sqrt();
                // Short arms hold the bar low, but nobody walks a cart
                // with its nose in the air: past a little tilt the bar
                // stays over the paws and rides above them.
                let tip = (rise.atan2(along) - BAR_UP.atan2(BAR_BACK)).clamp(-0.22, 0.1);
                let turn = yaw * Quat::from_rotation_x(tip);
                let mut axle = bar - turn * Vec3::new(0., BAR_UP, -BAR_BACK);
                axle.y = crate::ground_walker(&feed, axle).y + WHEEL_R;
                Transform::from_translation(axle).with_rotation(turn)
            }
        })
    };

    let mut drawn: HashMap<usize, ()> = HashMap::new();
    for (entity, mut load, mut tr, children) in &mut loads {
        let Some(want) = wanted.get(&load.person).filter(|w| w.look == load.out.look) else {
            commands.entity(entity).despawn();
            continue;
        };
        drawn.insert(load.person, ());
        let Some(to) = place(load.person, want) else { continue };
        if want.cart.is_some() {
            let ahead = to.rotation * Vec3::Z;
            let moved = (to.translation - load.last).dot(ahead);
            // A cut or a long jump is not a roll.
            if moved.abs() < 1. {
                load.spin = (load.spin + moved / WHEEL_R).rem_euclid(std::f32::consts::TAU);
            }
            load.last = to.translation;
            for &child in children.into_iter().flatten() {
                if let Ok(mut wheel) = wheels.get_mut(child) {
                    wheel.rotation = Quat::from_rotation_x(load.spin);
                }
                if let Ok(mut vis) = cargo.get_mut(child) {
                    *vis = if want.cart == Some(true) { Visibility::Inherited } else { Visibility::Hidden };
                }
            }
        }
        load.out = *want;
        *tr = to;
    }
    for (&i, want) in &wanted {
        if drawn.contains_key(&i) {
            continue;
        }
        let Some(at) = place(i, want) else { continue };
        let load = Load { person: i, out: *want, last: at.translation, spin: 0. };
        if want.cart.is_none() {
            commands.spawn((SceneRoot(server.load(want.look.model)), at, Visibility::Visible, load));
            continue;
        }
        commands.spawn((SceneRoot(server.load(CART)), at, Visibility::Visible, load)).with_children(|c| {
            for side in [-1., 1.] {
                c.spawn((SceneRoot(server.load(WHEEL)), Transform::from_xyz(side * TRACK, 0., 0.), CartWheel));
            }
            c.spawn((
                SceneRoot(server.load(STONE)),
                Transform::from_translation(BED),
                if want.cart == Some(true) { Visibility::Inherited } else { Visibility::Hidden },
                CartCargo,
            ));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every material the island walks has a way of being carried, and the
    /// long and the heavy go on a shoulder rather than in the arms.
    #[test]
    fn each_material_has_a_bearing() {
        assert_eq!(look("sea-salt").bearing, Bearing::Sack);
        assert_eq!(look("reclaimed-steel").bearing, Bearing::Long);
        assert_eq!(look("tarred-rope").bearing, Bearing::Coil);
        assert_eq!(look("paper-stock").bearing, Bearing::Arms);
        assert_eq!(look("something new").bearing, Bearing::Arms);
        assert!(look("paper-stock").grip > 0.);
    }
}
