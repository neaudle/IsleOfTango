//! Year-scale hunger. Every biological resident is sampled on the sample grid for
//! peak hunger and hungry samples, and for morning episodes: the stretch between
//! waking from sleep and the first meal. Each home is attributed to the kernel's own
//! walk estimate to the nearest serving counter, so no geometry is invented here.
use super::*;

/// The kernel's hunger threshold. `Sim` counts an unmet meal check when hunger is
/// above 430 after an activity completes (`actions.rs`), and the per-settlement
/// hunger minutes use the same line. The kernel keeps it as a literal, so it is
/// mirrored here rather than redefined.
pub(super) const HUNGRY_ABOVE: i32 = 430;

/// The distance buckets, nearest first. Every home falls into exactly one.
pub(super) const BUCKETS: [&str; 3] = ["near", "middle", "far"];

/// One resident's hunger samples and the morning in progress, if any.
#[derive(Clone, Default)]
struct Track {
    peak: i32,
    samples: u64,
    hungry_samples: u64,
    last_hunger: Option<i32>,
    asleep: bool,
    open: bool,
    hungry: bool,
    mornings: u64,
    hungry_mornings: u64,
    morning_minutes: u64,
    morning_peak: i32,
}

impl Track {
    /// One sample. The kernel only ever lowers hunger when a meal is eaten, so a
    /// sample lower than the one before it means a meal was eaten in between.
    fn record(&mut self, act: Act, hunger: i32, dt: u64) {
        let asleep = act == Act::Sleep;
        let ate = self.last_hunger.is_some_and(|last| hunger < last);
        let woke = self.last_hunger.is_some() && self.asleep && !asleep;
        let hungry = hunger > HUNGRY_ABOVE;
        self.samples += 1;
        self.peak = self.peak.max(hunger);
        if hungry {
            self.hungry_samples += 1
        }
        if self.open && (ate || asleep) {
            self.close()
        } else if woke {
            // A meal eaten in the same interval as the waking ends the morning
            // before it could be sampled hungry.
            self.mornings += 1;
            self.open = !ate;
        }
        if self.open && hungry {
            self.hungry = true;
            self.morning_minutes += dt;
            self.morning_peak = self.morning_peak.max(hunger);
        }
        self.last_hunger = Some(hunger);
        self.asleep = asleep;
    }

    fn close(&mut self) {
        if self.hungry {
            self.hungry_mornings += 1
        }
        self.open = false;
        self.hungry = false;
    }
}

/// Where a resident lives and the kernel's walk estimate to the nearest counter.
#[derive(Clone, Copy)]
struct Home {
    room: usize,
    /// Walk minutes and the counter's room, or `None` with no route to any counter.
    counter: Option<(u64, usize)>,
}

pub(super) struct HungerWatch {
    tracks: Vec<Option<Track>>,
    homes: Vec<Option<Home>>,
}

impl HungerWatch {
    /// Reads the kernel's walk estimates once, before the first advance, so the
    /// buckets cannot move with the weather of the window.
    pub(super) fn new(sim: &Sim, machine: &[bool]) -> Self {
        let data = &sim.state().data;
        let homes = machine
            .iter()
            .enumerate()
            .map(|(i, &icon)| {
                let room = data.people[i].home;
                let counter = data
                    .objects
                    .iter()
                    .filter_map(|o| Some((sim.walk_estimate(i, room, o.room)?, o.room)))
                    .min();
                (!icon).then_some(Home { room, counter })
            })
            .collect::<Vec<_>>();
        Self {
            tracks: homes
                .iter()
                .map(|home| home.as_ref().map(|_| Track::default()))
                .collect(),
            homes,
        }
    }

    pub(super) fn record(&mut self, i: usize, a: &sim_core::Agent, dt: u64) {
        if let Some(track) = self.tracks[i].as_mut() {
            track.record(a.act, a.hunger, dt)
        }
    }

    pub(super) fn finish(
        mut self,
        settlement: &[String],
        district: &[usize],
        cfg: &Config,
    ) -> HungerReport {
        let mut known: Vec<u64> = self
            .homes
            .iter()
            .flatten()
            .filter_map(|home| home.counter.map(|(minutes, _)| minutes))
            .collect();
        known.sort_unstable();
        let thirds = match known.len() {
            0 => (0, 0),
            n => (known[(n - 1) / 3], known[2 * (n - 1) / 3]),
        };
        let (near, middle) = cfg.walk_cuts.unwrap_or(thirds);
        let mut buckets: Vec<MorningBucket> = BUCKETS
            .iter()
            .map(|name| MorningBucket {
                bucket: (*name).into(),
                ..Default::default()
            })
            .collect();
        let mut residents = vec![];
        for (i, track) in self.tracks.iter_mut().enumerate() {
            let (Some(track), Some(home)) = (track.as_mut(), self.homes[i]) else {
                continue;
            };
            // A morning still open at the end of the window had no meal in it.
            if track.open {
                track.close()
            }
            let minutes = home.counter.map(|(minutes, _)| minutes);
            let slot = match minutes {
                Some(m) if m <= near => 0,
                Some(m) if m <= middle => 1,
                _ => 2,
            };
            let bucket = &mut buckets[slot];
            bucket.residents += 1;
            if let Some(m) = minutes {
                bucket.minutes_min = Some(bucket.minutes_min.map_or(m, |low| low.min(m)));
                bucket.minutes_max = Some(bucket.minutes_max.map_or(m, |high| high.max(m)));
            }
            bucket.mornings += track.mornings;
            bucket.hungry_mornings += track.hungry_mornings;
            bucket.morning_hunger_minutes += track.morning_minutes;
            bucket.peak_hunger = bucket.peak_hunger.max(track.peak);
            residents.push(ResidentHunger {
                resident: i,
                settlement: settlement[district[i]].clone(),
                home_room: home.room,
                counter_room: home.counter.map(|(_, room)| room),
                counter_minutes: minutes,
                bucket: BUCKETS[slot].into(),
                peak_hunger: track.peak,
                samples: track.samples,
                hungry_samples: track.hungry_samples,
                mornings: track.mornings,
                hungry_mornings: track.hungry_mornings,
                morning_hunger_minutes: track.morning_minutes,
                peak_morning_hunger: track.morning_peak,
            });
        }
        for bucket in buckets.iter_mut() {
            bucket.hungry_share = share(bucket.hungry_mornings, bucket.mornings);
        }
        let peak_hunger = residents.iter().map(|r| r.peak_hunger).max().unwrap_or(0);
        let mornings = residents.iter().map(|r| r.mornings).sum();
        let hungry_mornings = residents.iter().map(|r| r.hungry_mornings).sum();
        let hungry_morning_share = share(hungry_mornings, mornings);
        let bounds = cfg.hunger_bounds;
        let checks = vec![
            check(
                "peak hunger",
                bounds.max_peak_hunger as f64,
                peak_hunger as f64,
            ),
            check(
                "hungry morning share",
                bounds.max_hungry_morning_share,
                hungry_morning_share,
            ),
            check(
                "far hungry morning share",
                bounds.max_far_hungry_morning_share,
                buckets[2].hungry_share,
            ),
        ];
        HungerReport {
            threshold: HUNGRY_ABOVE,
            near_max_minutes: near,
            middle_max_minutes: middle,
            peak_hunger,
            hungry_samples: residents.iter().map(|r| r.hungry_samples).sum(),
            mornings,
            hungry_mornings,
            hungry_morning_share,
            pass: checks.iter().all(|check| check.pass),
            residents,
            buckets,
            bounds,
            checks,
        }
    }
}

fn share(part: u64, whole: u64) -> f64 {
    part as f64 / whole.max(1) as f64
}

fn check(name: &str, limit: f64, value: f64) -> BoundCheck {
    BoundCheck {
        name: name.into(),
        limit,
        value,
        pass: value <= limit,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two days at a 15-minute chunk on seed 42, the window the brief names.
    fn two_days() -> Config {
        Config::new(42, VILLAGE, 2 * 1440)
    }

    #[test]
    fn morning_hunger_fields_are_populated_and_every_home_has_one_bucket() {
        let report = evaluate(&two_days()).unwrap();
        let hunger = &report.hunger;
        let biological: usize = report.needs.iter().map(|need| need.residents).sum();
        assert_eq!(hunger.threshold, HUNGRY_ABOVE);
        assert_eq!(hunger.residents.len(), biological, "missing residents");
        assert_eq!(
            hunger
                .buckets
                .iter()
                .map(|b| b.bucket.as_str())
                .collect::<Vec<_>>(),
            BUCKETS
        );
        assert_eq!(
            hunger.buckets.iter().map(|b| b.residents).sum::<u64>() as usize,
            biological,
            "the buckets do not partition the homes"
        );
        assert!(hunger.near_max_minutes <= hunger.middle_max_minutes);
        let mut seen = std::collections::BTreeSet::new();
        for r in hunger.residents.iter() {
            assert!(seen.insert(r.resident), "resident {} twice", r.resident);
            assert_eq!(
                BUCKETS.iter().filter(|name| **name == r.bucket).count(),
                1,
                "{r:?} is not in exactly one bucket"
            );
            let expected = match r.counter_minutes {
                Some(m) if m <= hunger.near_max_minutes => "near",
                Some(m) if m <= hunger.middle_max_minutes => "middle",
                _ => "far",
            };
            assert_eq!(r.bucket, expected, "{r:?}");
            assert!(r.samples > 0, "{r:?} was never sampled");
            assert!(r.hungry_samples <= r.samples);
            assert!(r.hungry_mornings <= r.mornings);
            assert!(r.peak_morning_hunger <= r.peak_hunger);
            assert_eq!(r.counter_room.is_some(), r.counter_minutes.is_some());
        }
        assert!(
            hunger.residents.iter().any(|r| r.counter_minutes.is_some()),
            "the kernel estimated no walk to any counter"
        );
        assert!(hunger.peak_hunger > 0, "nobody ever got hungry");
        let woke = hunger.residents.iter().filter(|r| r.mornings > 0).count();
        assert!(
            woke * 2 > biological,
            "only {woke} of {biological} residents woke in two days"
        );
        assert_eq!(
            hunger.buckets.iter().map(|b| b.mornings).sum::<u64>(),
            hunger.mornings
        );
        assert_eq!(hunger.checks.len(), 3);
        assert_eq!(hunger.pass, hunger.checks.iter().all(|check| check.pass));
        for check in hunger.checks.iter() {
            assert_eq!(check.pass, check.value <= check.limit, "{check:?}");
        }
        let text = report.text();
        assert!(text.contains("hunger   threshold"), "{text}");
        assert!(text.contains("far"));
    }

    #[test]
    fn morning_hunger_reports_are_identical_for_identical_runs() {
        let one = evaluate(&two_days()).unwrap();
        let two = evaluate(&two_days()).unwrap();
        assert_eq!(one.hunger, two.hunger);
        assert!(one.same_state(&two), "the seed drifted");
        assert_eq!(one.hunger_text(), two.hunger_text());
        assert_eq!(
            serde_json::to_string(&one.hunger).unwrap(),
            serde_json::to_string(&two.hunger).unwrap()
        );
    }

    #[test]
    fn morning_hunger_bounds_judge_the_run_without_changing_it() {
        let loose = evaluate(&two_days()).unwrap();
        let strict = evaluate(&Config {
            hunger_bounds: HungerBounds {
                max_peak_hunger: 0,
                max_hungry_morning_share: 0.,
                max_far_hungry_morning_share: 0.,
            },
            walk_cuts: Some((0, 0)),
            ..two_days()
        })
        .unwrap();
        assert!(strict.same_state(&loose), "a bound changed the world");
        assert!(!strict.hunger.pass, "a zero peak bound passed");
        assert!(!strict.hunger.checks[0].pass);
        assert!(strict.text().contains("FAIL"));
        let homes = strict.hunger.residents.len() as u64;
        let far = &strict.hunger.buckets[2];
        assert!(far.residents > 0 && far.residents <= homes);
        assert!(
            Config {
                walk_cuts: Some((9, 3)),
                ..two_days()
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn morning_hunger_track_opens_at_waking_and_closes_at_the_first_meal() {
        let mut track = Track::default();
        track.record(Act::Sleep, 300, 15);
        track.record(Act::Sleep, 420, 15);
        track.record(Act::Wake, 420, 15);
        track.record(Act::Travel, 440, 15);
        track.record(Act::Travel, 450, 15);
        track.record(Act::Eat, 100, 15);
        track.record(Act::Work, 120, 15);
        assert_eq!(track.mornings, 1);
        assert_eq!(track.hungry_mornings, 1);
        assert_eq!(track.morning_minutes, 30);
        assert_eq!(track.morning_peak, 450);
        assert_eq!(track.peak, 450);
        assert_eq!(track.hungry_samples, 2);
        // A waking that eats before the next sample is a morning, but not a hungry one.
        track.record(Act::Sleep, 200, 15);
        track.record(Act::Eat, 50, 15);
        track.record(Act::Work, 500, 15);
        assert_eq!(track.mornings, 2);
        assert_eq!(track.hungry_mornings, 1);
    }
}
