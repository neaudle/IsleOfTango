// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::events::BotEvent::{BotAnswered, Loaded, MetBot, SetUp};
use crate::game::events::FlockEvent::{Followed, Herded};
use crate::game::events::PeopleEvent::{Answered, Bumped, Charged, Floored, Gifted, Handed, Lifted, Met, Peered, PutOut, Righted, Showed, Sledged, Spilled, Urged};
use crate::game::events::FootballEvent::{Returned, Scored};
use crate::game::events::OttersEvent::Came;
use crate::game::events::ShoppingEvent::Saved;
use crate::game::events::UmbrellaEvent;
use super::{Event, Game};
use crate::cargo::ItemKind;
use crate::island;
use crate::people::{self, Answer, Shown};
use crate::rover::STEP;
use crate::wear::{self, Gift};
use glam::Vec3;

impl Game {
    pub(super) fn step_community(&mut self, minute: f32) {
        let encounters = self.events.len();
        self.step_kickabouts();
        self.step_residents();
        self.receive_replies(encounters);
        self.step_flock(minute);
        self.react(encounters);
    }

    fn step_residents(&mut self) {
        self.face.step(STEP);
        let shown = if let Some(sign) = self.face.showing() {
            let item = self.in_question();
            // Everybody knows where the jetty's battery goes.
            let belongs = item.filter(|&i| self.items[i].kind == ItemKind::Battery).map(|_| {
                let c = island::JETTY_CRADLE;
                Vec3::new(c.x, self.world.height(c.x, c.y) + 0.3, c.y)
            });
            // And whose dinner tin or regular load it is, and where that person is just now.
            let whose = item.and_then(|i| self.tin_for(i).or(self.bound_for(i).map(|(who, _)| who)));
            // And which wall is waiting on boards: the village talks.
            let hole = item.filter(|&i| self.items[i].kind == ItemKind::Boards).and_then(|_| self.wants_boards()).map(|h| self.holes[h]);
            let belongs = belongs.or(hole.map(|h| h.sill(&self.world.obstacles[h.ob]) + Vec3::Y * 0.4));
            let whose = whose.or(hole.and_then(|h| h.keeper));
            let belongs = belongs.or(whose.map(|w| {
                let p = &self.people[w];
                let at = if p.outdoors() { p.pos } else { Vec3::new(p.door.x, self.world.height(p.door.x, p.door.y), p.door.y) };
                at + Vec3::Y * p.build.height * 0.6
            }));
            // And the nearest post that works, for a rover running flat.
            let here = glam::Vec2::new(self.rover.pos.x, self.rover.pos.z);
            let live = |j: &usize| self.world.places[*j].charger || (self.world.places[*j].name == island::JETTY && self.jetty_power);
            let post = (0..self.world.places.len())
                .filter(|_| sign == crate::face::Sign::Low)
                .filter(live)
                .min_by(|&x, &y| self.world.places[x].pos.distance(here).total_cmp(&self.world.places[y].pos.distance(here)));
            Some(Shown { found: &self.found, heard: &self.heard, sign, serial: self.face.serial, item, belongs, whose, post })
        } else { None };
        if let (Some(s), Some(bot)) = (shown, &mut self.bot)
            && bot.read(&self.rover, s.sign, s.serial)
        {
            self.events.push(Event::Bot(BotAnswered));
        }
        // And what it is saying with its body, to anybody placed to see it.
        let lit = self.rover.lamps(self.light()).0;
        if let Some(gesture) = self.body.step(&self.rover, lit, STEP) {
            // Its own eyes crease for a moment: the driver sees it was a gesture.
            self.face.glad = self.face.glad.max(1.0);
            if let Some(bot) = &mut self.bot
                && bot.hailed(&self.rover, gesture)
            {
                self.events.push(Event::Bot(BotAnswered));
            }
        }
        // Throttle on, wheels going round, and the machine going nowhere. It
        // lingers a while after the driver lets up, and is over once it rolls.
        let r = &self.rover;
        let (pace, radius) = (r.speed(), r.spec.wheel_radius);
        let spinning = r.wheels.iter().any(|w| (w.spin * radius - pace).abs() > 0.6);
        // Up against something solid it is not stuck, it is being stopped:
        // nobody helps a machine through a wall, a ewe or a neighbour.
        let way = r.throttle.signum();
        let lead = r.pos + r.rot * (r.spec.body_offset + Vec3::Z * (r.spec.end(if way > 0.0 { crate::kit::End::Nose } else { crate::kit::End::Tail }) - way * 0.3));
        let wall = self.world.obstacles_near(lead.x, lead.z).any(|ob| {
            let q = ob.to_local(lead).abs();
            q.x < ob.half.x + 0.3 && q.z < ob.half.z + 0.3 && q.y < ob.half.y + 0.4
        });
        let flat = |p: Vec3| glam::Vec2::new(p.x - lead.x, p.z - lead.z).length();
        let body = self.people.iter().any(|p| p.outdoors() && !matches!(p.doing, people::Doing::Pushing(_)) && flat(p.pos) < 0.75)
            || self.flock.as_ref().is_some_and(|f| f.sheep.iter().any(|s| flat(s.pos) < 0.8))
            || self.bot.as_ref().is_some_and(|b| flat(b.rover.pos) < 0.8);
        let trying = r.throttle.abs() > 0.4 && spinning && r.vel.length() < 0.35 && !r.tipped() && !r.flooded && !wall && !body && !self.people.iter().any(|p| p.holding_rover());
        self.bogged = if trying { self.bogged + STEP } else if r.vel.length() > 1.5 { 0.0 } else { (self.bogged - 0.25 * STEP).max(0.0) };
        let words = self.pantry.words(self.clock);
        let around = people::Around {
            words: &words,
            bot_over: self.bot.as_ref().map_or(0.0, |b| b.over),
            bot: self.bot.as_mut().map(|b| &mut b.rover),
            chores: &self.chores,
            tasks: &self.tasks,
            sore: &self.sore,
            owed: &self.owed,
            shown,
            gesture: self.body.showing(),
            world: &self.world,
            rover: &mut self.rover,
            arm: &mut self.arm,
            items: &mut self.items,
            clock: self.clock,
            over: self.over,
            bogged: self.bogged,
            sights: &self.open_sights,
            towing: self.tow.item(),
            found: &self.found,
        };
        people::step(&mut self.people, &mut self.errands, around, STEP, &mut self.events);
        self.work_walls(STEP);
    }

    fn step_kickabouts(&mut self) {
        let held = self.arm.held.map(|h| h.item);
        let r = &self.rover;
        let aboard = |items: &[crate::cargo::Item], i: usize| {
            let q = r.rot.inverse() * (items[i].pos - r.pos);
            held == Some(i) || r.spec.over_lid(q) && items[i].vel.distance(r.vel) < 1.0
        };
        self.kickabouts.step(&self.world, &mut self.people, &mut self.items, r, aboard, self.clock, STEP, &mut self.events);
        self.umbrellas.step(&self.world, &self.weather, &mut self.people, &mut self.items, r, aboard, self.clock, STEP, &mut self.events);
        self.shopping.step(&self.world, &mut self.people, &mut self.items, r, aboard, self.clock, STEP, &mut self.events);
    }

    fn receive_replies(&mut self, start: usize) {
        let mut given = false;
        for event in &self.events[start..] {
            match *event {
                Event::Pantry(event) => self.pantry.note(event, &self.people, self.clock),
                Event::People(Answered(_, Answer::Directions(j) | Answer::Post(j)) | Urged(_, j)) => self.heard[j] = true,
                Event::People(Gifted(who)) => {
                    if let Some(what) = self.owed.iter().find(|(w, _)| *w == who).map(|(_, k)| *k).filter(|&k| !self.wear.has(k)) {
                        self.wear.gifts.push(Gift { what, t: self.clock });
                    }
                    given = true;
                }
                _ => {}
            }
        }
        if given {
            self.owe();
        }
    }

    fn step_flock(&mut self, minute: f32) {
        let start = self.events.len();
        if let Some(flock) = &mut self.flock {
            let hit = match &mut self.bot {
                Some(bot) => flock.step(&self.world, &mut [&mut self.rover, &mut bot.rover], &self.people, minute, STEP, &mut self.events),
                None => flock.step(&self.world, &mut [&mut self.rover], &self.people, minute, STEP, &mut self.events),
            };
            if hit {
                self.face.wince = 1.2;
            }
            // Sorrel sees one of hers brought back.
            if self.events[start..].iter().any(|e| matches!(e, Event::Flock(Herded(_))))
                && let Some(p) = self.people.get_mut(island::SORREL).filter(|p| p.outdoors() && p.pos.distance(self.rover.pos) < 70.0)
            {
                p.wave = 2.5;
            }
        }
    }

    fn react(&mut self, start: usize) {
        for event in &self.events[start..] {
            match event {
                Event::People(Handed(..) | Righted(_) | Met(_) | Gifted(_) | Charged(_) | Peered(_) | Sledged(_) | Lifted(..) | Showed(..) | Answered(_, Answer::Wave | Answer::Nod | Answer::Charge))
                | Event::Bot(BotAnswered)
                | Event::Otters(Came)
                | Event::Football(Returned(_) | Scored(_, true, _))
                | Event::Shopping(Saved(..))
                | Event::Umbrella(UmbrellaEvent::Saved(..) | UmbrellaEvent::Sheltered(_))
                | Event::Flock(Herded(_) | Followed) => self.face.glad = 2.5,
                Event::Bot(Loaded(..) | SetUp(_)) => {
                    if let Some(bot) = &mut self.bot {
                        bot.glad = 2.5;
                    }
                }
                Event::People(Bumped(_) | Floored(_) | Spilled(_) | PutOut(..) | Answered(_, Answer::Blame)) => self.face.wince = 1.2,
                _ => {}
            }
        }
    }

    pub(super) fn check_chores(&mut self) {
        if let Some(bot) = self.bot.as_mut().filter(|b| !b.met && b.rover.pos.distance(self.rover.pos) < 9.0) {
            bot.met = true;
            self.events.push(Event::Bot(MetBot));
        }
        self.turn_tins();
        self.mind_runs();
        self.mind_stores();
        self.mind_walls();
        self.owe();
        self.pantry.forget(self.clock);
        self.open_sights();
    }

    /// Who would take the rover somewhere if it stood beside them now: it
    /// has brought them what they were waiting for, it has not been there,
    /// and there is light to see by.
    fn open_sights(&mut self) {
        let day = self.light() > super::DUSK + 0.05 && self.sky.fog < 0.5;
        let due = |s: &&people::Sight| day && self.found[s.place].is_none() && self.errands.get(s.errand).is_some_and(|e| e.delivered.is_some());
        self.open_sights = self.sights.iter().filter(due).copied().collect();
    }

    pub(super) fn step_otters(&mut self) {
        let Some(otters) = &mut self.otters else { return };
        let start = self.events.len();
        let night = super::sun_height((self.clock.rem_euclid(super::DAY) / 60.0) as f32) < super::DUSK;
        otters.step(&self.world, &self.rover, self.body.showing(), night, STEP, &mut self.events);
        self.react(start);
    }

    /// Work out who has a keepsake for the rover that it does not wear yet.
    pub(super) fn owe(&mut self) {
        self.owed = wear::KEEPSAKES.into_iter().filter(|&k| k.who() < self.people.len() && !self.wear.has(k) && k.earned(&self.errands, &self.ledger)).map(|k| (k.who(), k)).collect();
    }
}
