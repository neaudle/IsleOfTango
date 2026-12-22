//! A swim stays inside the harbor room and always returns by its own shore.
use super::*;
use geography::ground::Ground;

pub const OFFER: &str = "shore swimming";
const OUT: Minute = 12;
const BACK: Minute = 12;
const RESCUE: Minute = 8;
/// Longest swim from the dry bank, in metres. The Reach shore is a gentle
/// beach: deep water lies 30 to 40 m beyond ground that stays dry at high tide.
pub const SWIM_REACH: f64 = 45.;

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
    let (room, columns) = survey(seed, data)?;
    columns
        .into_iter()
        .find_map(|c| c.ok())
        .map(|spot| (room, spot))
}

/// Shore columns south of the harbor, in order of preference: east of the
/// pier first, then west beyond the working floats. Each is a usable swim or
/// the reason it is not, so a failed survey says what the coast is like.
fn survey(seed: u64, data: &Content) -> Option<(Id, Vec<Result<SwimSpot, String>>)> {
    let room = data
        .rooms
        .iter()
        .position(|r| r.key == "reach-harbor" && r.outdoor)?;
    let r = &data.rooms[room];
    let ground = Ground::new(seed, data);
    let east = (0..=12).map(|k| 24. + 8. * f64::from(k));
    let west = (0..=9).map(|k| -48. - 8. * f64::from(k));
    let columns = east
        .chain(west)
        .map(|dx| column(&ground, r.x + dx, r.y))
        .collect();
    Some((room, columns))
}

/// A straight swim south from the harbor's dry bank. It stays within reach of
/// that bank even at the ends of the tidal range.
fn column(ground: &Ground, x: f64, start: f64) -> Result<SwimSpot, String> {
    let level = geography::ground::SEA_LEVEL;
    let height = |y| ground.height(x, y);
    let at = |y: f64| format!("x {x:.0}: {:.1} m at y {y:.0}", height(y));
    let y = (0..=400)
        .map(|m| start + f64::from(m))
        .find(|&y| height(y) < level - 1.5)
        .ok_or_else(|| format!("x {x:.0}: no water within 400 m"))?;
    let water = y + 5.;
    let exit = (1..=(SWIM_REACH - 5.) as i32)
        .map(|m| y - f64::from(m))
        .find(|&y| height(y) >= level + 0.9)
        .ok_or_else(|| {
            format!(
                "no dry bank within reach of deep water; {}",
                at(water - SWIM_REACH)
            )
        })?;
    if exit < start {
        return Err(format!("x {x:.0}: bank lies north of the harbor"));
    }
    if let Some(m) =
        (0..=((exit - start) as i32)).find(|&m| height(start + f64::from(m)) < level + 0.8)
    {
        return Err(format!(
            "wet ground on the walk to the bank; {}",
            at(start + f64::from(m))
        ));
    }
    if let Some(m) = (0..=((water - exit) as i32)).find(|&m| {
        let y = exit + f64::from(m);
        (height(y + 1.) - height(y)).abs() > 0.55
    }) {
        return Err(format!("steep shore; {}", at(exit + f64::from(m))));
    }
    if height(water) >= level - 1.1 {
        return Err(format!("swim ends in shallows; {}", at(water)));
    }
    Ok(SwimSpot {
        exit: [x, exit, height(exit)],
        water: [x, water, level],
    })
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
                    if let Some(helper) = swim.helper {
                        self.owe_thanks(crate::thanks::Rescue::Swimmer, helper, i, room, event);
                    }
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
        let Some((room, site)) = sim.swim_venue else {
            let (_, columns) = survey(42, &sim.s.data).expect("Reach Harbor is outdoors");
            let reasons: Vec<_> = columns.into_iter().filter_map(|c| c.err()).collect();
            panic!("Reach Harbor has no swimming exit: {reasons:#?}");
        };
        assert_eq!(sim.s.data.rooms[room].key, "reach-harbor");
        assert!(site.exit[2] >= geography::ground::SEA_LEVEL + 0.8);
        let ground = Ground::new(42, &sim.s.data);
        assert!(ground.height(site.water[0], site.water[1]) < geography::ground::SEA_LEVEL - 1.);
        assert!((site.water[1] - site.exit[1]) <= SWIM_REACH);
    }
}
