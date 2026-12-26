//! The camp of a trip as it stands this minute, for whoever is watching.
//!
//! Nothing here is kept or decided: it is read off the trip's own journal, so
//! what is seen at the far place is what the journal says happened there.
use super::*;

/// When a camp stirs. The same minute the sleepers are woken.
pub const DAWN: Minute = 6 * 60 + 30;
/// How long putting the camp up takes to watch.
pub const PITCHING: Minute = 25;
/// What the night's note says when the wind had the tent.
pub(super) const BLOWN: &str = "took the tent off its pegs";

/// What is going on at the camp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    /// Packs down, getting their breath.
    Arrived,
    /// Looking round the place.
    Exploring,
    /// Putting the camp up.
    Pitching,
    /// Camp made, nothing cooking yet.
    Settled,
    Supper,
    Evening,
    Asleep,
    /// Up, with something hot, before the walk home.
    Dawn,
    /// Kept here: someone hurt, or the weather.
    Held,
    /// Gone home. The fire ring stays.
    Left,
}

/// What they sleep under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover {
    Tent,
    /// A roof that already stood there.
    Roof,
    /// A wall of stones and turf they built.
    Windbreak,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Camp {
    pub serial: u32,
    pub place: Id,
    pub kind: Kind,
    pub party: Vec<Id>,
    pub scene: Scene,
    /// When this scene began.
    pub since: Minute,
    pub cover: Cover,
    /// When the camp was made, once it has been.
    pub pitched: Option<Minute>,
    /// When the fire was lit.
    pub lit: Option<Minute>,
    /// The wind took the tent in the night.
    pub blown: bool,
    pub stove: bool,
    pub lamp: bool,
    pub tarp: bool,
    /// Whoever made supper.
    pub cook: Option<Id>,
    pub hurt: Option<Id>,
    /// Two who fell out here.
    pub row: Option<(Id, Id)>,
    /// The journal's last sentence.
    pub line: String,
}

impl Camp {
    /// Whether anyone is at it.
    pub fn kept(&self) -> bool {
        self.scene != Scene::Left
    }
}

impl Sim {
    /// Every camp out on the island now, and the cold rings of those the
    /// island still remembers.
    pub fn camps(&self) -> Vec<Camp> {
        let now = self.s.clock.now;
        let mut camps: Vec<Camp> = self
            .s
            .treks
            .made
            .iter()
            .filter_map(|t| self.camp_of(t, now))
            .collect();
        // One ring a place: the latest fire is built on the last one's stones.
        let mut seen = vec![];
        camps.reverse();
        camps.retain(|c| {
            let first = !seen.contains(&c.place);
            seen.push(c.place);
            first || c.kept()
        });
        camps.reverse();
        camps
    }

    fn camp_of(&self, t: &Trek, now: Minute) -> Option<Camp> {
        let arrived = t.marks.iter().position(|m| m == "arrived")?;
        let beats = || t.marks.iter().zip(&t.steps).skip(arrived);
        let when = |kind: &str| {
            beats()
                .filter(|(m, _)| m.as_str() == kind)
                .map(|(_, (at, _))| *at)
                .last()
        };
        let pitched = when("made camp");
        let supper = when("supper");
        let left = matches!(t.stage, Stage::Back | Stage::Done);
        if left && pitched.is_none() {
            return None;
        }
        let s = self.trek_spot(t.place);
        let minute = now % 1440;
        let dark = !(DAWN..21 * 60 + 40).contains(&minute);
        let (scene, since) = if left {
            (Scene::Left, t.end.map_or(t.since, |(at, _)| at))
        } else if matches!(t.stage, Stage::Night | Stage::Held) && dark {
            (Scene::Asleep, t.since)
        } else if t.stage == Stage::Held {
            (Scene::Held, t.since.max(now - minute + DAWN))
        } else if t.stage == Stage::Night {
            (Scene::Dawn, now - minute + DAWN)
        } else if let Some(at) = when("evening").or(when("fell out")) {
            (Scene::Evening, at)
        } else if let Some(at) = supper {
            (Scene::Supper, at)
        } else if let Some(at) = pitched {
            if now < at + PITCHING {
                (Scene::Pitching, at)
            } else {
                (Scene::Settled, at + PITCHING)
            }
        } else if let Some(at) = when("explored") {
            (Scene::Exploring, at)
        } else {
            (Scene::Arrived, t.since)
        };
        let cover = if t.has(Gear::Tent) {
            Cover::Tent
        } else if s.roof {
            Cover::Roof
        } else {
            Cover::Windbreak
        };
        Some(Camp {
            serial: t.serial,
            place: t.place,
            kind: s.kind,
            party: t.party.clone(),
            scene,
            since,
            cover,
            pitched,
            lit: pitched.map(|at| supper.map_or(at + PITCHING + 20, |s| s.min(at + PITCHING + 20))),
            blown: beats().any(|(_, (_, text))| text.contains(BLOWN)),
            stove: t.has(Gear::Stove),
            lamp: t.has(Gear::Lamp),
            tarp: t.has(Gear::Tarp),
            cook: supper.map(|_| t.party[(self.trek_draw(t.serial, 5) as usize) % t.party.len()]),
            hurt: t.hurt.filter(|h| t.party.contains(h)),
            row: t.row,
            line: t.steps.last().map(|(_, text)| text.clone()).unwrap_or_default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A camp goes through its evening in the order the journal tells it,
    /// with everyone the journal names, and leaves a ring behind.
    #[test]
    #[ignore = "runs two weeks of the full island"]
    fn a_camp_follows_its_journal() {
        let mut sim = Sim::new(42, crate::ISLAND);
        let mut seen = vec![];
        for step in 1..=14 * 96 {
            sim.advance(step * 15);
            for c in sim.camps() {
                if !seen.contains(&(c.serial, c.scene)) {
                    println!(
                        "{} #{} {:?} {:?} lit {:?} cook {:?} {}",
                        sim.s.clock.now, c.serial, c.scene, c.cover, c.lit, c.cook, c.line
                    );
                    seen.push((c.serial, c.scene));
                }
                if c.kept() {
                    assert!(!c.party.is_empty());
                    assert!(c.since <= sim.s.clock.now, "{c:?}");
                }
            }
        }
        let order: Vec<Scene> = seen
            .iter()
            .filter(|(serial, _)| *serial == seen[0].0)
            .map(|(_, scene)| *scene)
            .collect();
        for wanted in [Scene::Exploring, Scene::Supper, Scene::Evening, Scene::Asleep, Scene::Left] {
            assert!(order.contains(&wanted), "{wanted:?} missing from {order:?}");
        }
        let at = |scene| order.iter().position(|s| *s == scene).unwrap();
        assert!(at(Scene::Exploring) < at(Scene::Supper));
        assert!(at(Scene::Supper) < at(Scene::Evening));
        assert!(at(Scene::Evening) < at(Scene::Asleep));
        assert!(at(Scene::Asleep) < at(Scene::Left));
    }
}
