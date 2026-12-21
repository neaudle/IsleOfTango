//! A swim stays inside the harbor room and always returns by its own shore.
use super::*;
use geography::ground::Ground;

pub const OFFER: &str = "shore swimming";
const OUT: Minute = 12;
const BACK: Minute = 12;
const RESCUE: Minute = 8;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct SwimSpot {
    pub exit: Waypoint,
    pub water: Waypoint,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Swim {
    pub spot: SwimSpot,
    pub phase: SwimPhase,
    event: u64,
    helper: Option<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SwimPhase {
    Out,
    Back,
    Distress,
    Rescue,
    Recover,
    Helping,
}

impl SwimPhase {
    pub fn caption(self) -> &'static str {
        match self {
            Self::Out | Self::Back => "Swimming by the shore",
            Self::Distress => "Needs help in the water",
            Self::Recover => "Returning to shore",
            Self::Rescue => "Being helped ashore",
            Self::Helping => "Helping a swimmer ashore",
        }
    }
}

pub(super) fn venue(seed: u64, data: &Content, nurse: Option<Id>) -> Option<(Id, SwimSpot)> {
    nurse?;
    let room = data
        .rooms
        .iter()
        .position(|r| r.key == "reach-harbor" && r.outdoor)?;
    let r = &data.rooms[room];
    let ground = Ground::new(seed, data);
    let level = geography::ground::SEA_LEVEL;
    // East of the pier and west-side working floats. The swim stays within
    // reach of the dry bank even at the ends of the tidal range.
    for x in [r.x + 24., r.x + 32., r.x + 40.] {
        let height = |y| ground.height(x, y);
        let Some(y) = (0..=400)
            .map(|m| r.y + f64::from(m))
            .find(|&y| height(y) < level - 1.5)
        else {
            continue;
        };
        let water = y + 5.;
        let Some(exit) = (1..=22)
            .map(|m| y - f64::from(m))
            .find(|&y| height(y) >= level + 0.9)
        else {
            continue;
        };
        if exit < r.y
            || (0..=((exit - r.y) as i32)).any(|m| height(r.y + f64::from(m)) < level + 0.8)
            || (0..=((water - exit) as i32)).any(|m| {
                let y = exit + f64::from(m);
                (height(y + 1.) - height(y)).abs() > 0.55
            })
            || height(water) >= level - 1.1
        {
            continue;
        }
        return Some((
            room,
            SwimSpot {
                exit: [x, exit, height(exit)],
                water: [x, water, level],
            },
        ));
    }
    None
}

impl Sim {
    pub(super) fn swim_offer(&self, i: Id) -> Option<Id> {
        let (room, _) = self.swim_venue?;
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let now = self.s.clock.now;
        if p.machine.is_some()
            || self.s.data.district(p.home) != self.s.data.district(room)
            || a.last_swim_day == Some(now / 1440)
            || a.boat.is_some()
            || self.present[room]
                .iter()
                .any(|&j| self.get(j).swim.is_some())
            || a.hunger >= 190
            || a.fatigue >= 630
            || a.ill_until > now
            || self.clinic_recovery_pending(i)
            || self.on_shift(i)
            || self.second_shift_open(i).is_some()
            || !(self.free_daytime(i, now % 1440)
                || self
                    .leisure_hour(i)
                    .is_some_and(|from| (from..1140).contains(&(now % 1440))))
            || self.sun_altitude() < 10.
        {
            return None;
        }
        let w = self.weather();
        (w.celsius >= 10 && w.wind_kmh < 22 && !w.fog && !w.precip).then_some(room)
    }

    pub(super) fn start_swim(&mut self, i: Id, room: Id) {
        let Some((venue, spot)) = self.swim_venue else {
            self.start(i, Wait, room, 8);
            return;
        };
        if self.swim_offer(i) != Some(venue) || room != venue {
            self.start(i, Wait, room, 8);
            return;
        }
        let event = self.swim_note(
            i,
            "entered",
            None,
            "went for a swim beside Reach Harbor.".into(),
            0,
        );
        self.start(i, Wait, room, OUT);
        self.edit(i).last_swim_day = Some(self.s.clock.now / 1440);
        self.edit(i).swim = Some(Swim {
            spot,
            phase: SwimPhase::Out,
            event,
            helper: None,
        });
    }

    pub(super) fn continue_swim(&mut self, i: Id) -> bool {
        let a = self.get(i);
        let room = a.room;
        if let Some(mut swim) = a.swim {
            let now = self.s.clock.now;
            match swim.phase {
                SwimPhase::Out => {
                    let w = self.weather();
                    // Most roughening swims simply turn back. Use one draw for
                    // the whole outing so repeated turns cannot inflate the risk.
                    let risk = draw(self.s.seed, i, a.start + 61317);
                    let distress =
                        (w.wind_kmh >= 22 || w.precip || w.celsius < 8) && risk % 16 == 0;
                    let minutes = if distress {
                        swim.phase = SwimPhase::Distress;
                        swim.event = self.swim_note(
                            i,
                            "distress",
                            None,
                            "needs help in the water beside Reach Harbor.".into(),
                            swim.event,
                        );
                        24
                    } else {
                        swim.phase = SwimPhase::Back;
                        BACK
                    };
                    self.start(i, Wait, room, minutes);
                    self.edit(i).swim = Some(swim);
                    return true;
                }
                SwimPhase::Distress => {
                    swim.phase = SwimPhase::Recover;
                    self.start(i, Wait, room, BACK);
                    self.edit(i).swim = Some(swim);
                    return true;
                }
                SwimPhase::Rescue | SwimPhase::Recover => {
                    let detail = swim.helper.map_or_else(
                        || "made it back to the shore at Reach Harbor.".into(),
                        |j| {
                            format!(
                                "reached the shore at Reach Harbor with help from {}.",
                                self.s.data.people[j].name
                            )
                        },
                    );
                    let event = self.swim_note(i, "ashore", swim.helper, detail, swim.event);
                    if draw(self.s.seed, i, now / 1440 + 62009) % 3 == 0 {
                        self.clinic_after_swim(i, event);
                    }
                }
                SwimPhase::Back | SwimPhase::Helping => {}
            }
            self.edit(i).swim = None;
            return false;
        }

        if self.swim_venue.map(|(venue, _)| venue) != Some(room)
            || self.s.data.people[i].job != room
            || self.s.data.people[i].machine.is_some()
            || a.boat.is_some()
            || a.ill_until > self.s.clock.now
        {
            return false;
        }
        let Some((patient, mut swim)) = self.present[room].iter().find_map(|&j| {
            let a = self.get(j);
            let swim = a.swim?;
            (swim.phase == SwimPhase::Distress && a.end > self.s.clock.now).then_some((j, swim))
        }) else {
            return false;
        };
        let responder = &self.s.data.people[i].name;
        // Arriving crews unload in finish() before they can take this turn.
        let landed = self
            .s
            .events
            .iter()
            .rev()
            .take_while(|e| e.time == self.s.clock.now)
            .find(|e| e.actor == i && e.system == "resources" && e.kind == "landed catch")
            .map(|e| e.id);
        let detail = if landed.is_some() {
            format!("is being helped ashore by {responder}, who just unloaded their catch.")
        } else {
            format!("is being helped ashore by {responder}.")
        };
        swim.event = self.log(
            patient,
            OFFER,
            "rescue",
            Some(i),
            format!("{} {detail}", self.s.data.people[patient].name),
            Payload::ShoreSwim,
            std::iter::once(swim.event).chain(landed).collect(),
        );
        swim.phase = SwimPhase::Rescue;
        swim.helper = Some(i);
        self.start(i, Wait, room, RESCUE);
        self.start(patient, Wait, room, RESCUE);
        self.edit(patient).swim = Some(swim);
        self.edit(i).swim = Some(Swim {
            phase: SwimPhase::Helping,
            ..swim
        });
        true
    }

    fn swim_note(
        &mut self,
        i: Id,
        kind: &str,
        helper: Option<Id>,
        detail: String,
        parent: u64,
    ) -> u64 {
        self.log(
            i,
            OFFER,
            kind,
            helper,
            format!("{} {detail}", self.s.data.people[i].name),
            Payload::ShoreSwim,
            (parent != 0).then_some(parent).into_iter().collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reach_harbor_swim_has_a_dry_exit() {
        let sim = Sim::new(42, VILLAGE);
        let (room, site) = sim.swim_venue.expect("Reach Harbor has a swimming exit");
        assert_eq!(sim.s.data.rooms[room].key, "reach-harbor");
        assert!(site.exit[2] >= geography::ground::SEA_LEVEL + 0.8);
        let ground = Ground::new(42, &sim.s.data);
        assert!(ground.height(site.water[0], site.water[1]) < geography::ground::SEA_LEVEL - 1.);
        assert!((site.water[1] - site.exit[1]) <= 27.);
    }
}
