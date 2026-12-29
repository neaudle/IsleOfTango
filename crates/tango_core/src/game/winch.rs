// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's line winch and the hook on the end of its cord (`winch.rs`).

use super::{Event, Game};
use crate::game::events::WinchEvent;
use crate::kit::{Fitting, Turn};
use crate::rover::STEP;
use crate::winch::{Change, LINE, Lever, SWING};
use glam::{Vec2, Vec3, Vec3Swizzles};

impl Game {
    /// Where the line leaves the drum, if a winch is fitted.
    pub fn fairlead(&self) -> Option<Vec3> {
        if !self.kit.has(Fitting::Winch) {
            return None;
        }
        let r = &self.rover;
        Some(r.pos + r.rot * crate::winch::fairlead(&r.spec))
    }

    /// A wagon is on the tail hook, right where the winch would throw.
    pub fn winch_blocked(&self) -> bool {
        self.winch.stowed() && self.towing().is_some() && self.kit.has(Fitting::Winch) && self.kit.layout.winch.turn == Turn::Tail
    }

    /// Throw the hook: straight out of the side the winch faces, or towards
    /// a level direction `aim` as far round as the thrower swings.
    pub fn cast_winch(&mut self, aim: Option<Vec2>) -> bool {
        let Some(from) = self.fairlead().filter(|_| !self.winch_blocked()) else { return false };
        let faces = self.kit.layout.winch.turn;
        let out = (self.rover.rot * faces.out()).xz().normalize_or(Vec2::NEG_Y);
        // Off any side but the nose, with the driver looking the other way,
        // it goes straight out.
        let aim = aim.filter(|aim| faces == Turn::Nose || aim.dot(out) > 0.0);
        let aim = aim.map_or(out, |aim| {
            let turn = out.angle_to(aim.normalize_or(out)).clamp(-SWING, SWING);
            Vec2::from_angle(turn).rotate(out)
        });
        let thrown = self.winch.cast(from, aim, self.rover.point_vel(from));
        if thrown {
            self.record(Event::Winch(WinchEvent::Cast));
        }
        thrown
    }

    /// Move the drum's lever: the same way again puts it back to hold.
    pub fn winch_lever(&mut self, to: Lever) {
        self.winch.pull_lever(to);
    }

    /// With the drum turning on a set hook, the motors let the wheels roll
    /// the way the line is taking the rover, as they do for the arm
    /// (`Rover::hauling`): towards the hook winding in, away paying out.
    pub(super) fn winch_haul(&self) -> Option<f32> {
        let (hook, fairlead) = (self.winch.hook_at()?, self.fairlead()?);
        self.winch.set()?;
        let ahead = (hook - fairlead).normalize_or_zero().dot(self.rover.forward());
        // Wheels do not roll sideways: pulled square across, they hold.
        if ahead.abs() < 0.25 {
            return None;
        }
        let ahead = ahead.signum();
        match self.winch.lever {
            Lever::In => Some(ahead),
            Lever::Out => Some(-ahead),
            Lever::Hold => None,
        }
    }

    pub(super) fn pull_winch(&mut self) {
        let Some(fairlead) = self.fairlead() else {
            // Taken off the rover, the winch takes its line with it.
            if !self.winch.stowed() {
                self.winch.stow();
            }
            return;
        };
        // Whatever carried the rover off faster than a line could follow
        // (a tow, the ferry) brought the hook along.
        if self.winch.hook_at().is_some_and(|hook| hook.distance(fairlead) > LINE + 4.0) {
            self.winch.stow();
            return;
        }
        let world = self.world.clone();
        let Some(change) = self.winch.step(&mut self.rover, &world, fairlead, self.sky.wet, STEP) else { return };
        self.events.push(Event::Winch(match change {
            Change::Bit { fast } => WinchEvent::Bit { fast },
            Change::Tore => WinchEvent::Tore,
            Change::Freed => WinchEvent::Freed,
            Change::Short => WinchEvent::Short,
            Change::Home => WinchEvent::Home,
            Change::Spent => WinchEvent::Spent,
        }));
    }
}
