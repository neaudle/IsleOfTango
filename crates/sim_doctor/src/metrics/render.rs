//! Human-readable report generated solely from the measured records.
use super::{Report, routine::glyph};

impl Report {
    /// A compact readable rendering of the same data the JSON form carries.
    pub fn text(&self) -> String {
        use std::fmt::Write;
        let mut out = String::new();
        let _ = write!(
            out,
            "sim_doctor {} seed {} residents {} for {} minutes, sampled every {} minutes\n\
             state {}  replay {}  workers {}  resume {}\n",
            self.scenario,
            self.seed,
            self.people,
            self.minutes,
            self.sample_minutes,
            self.state_hash,
            yes(self.checks.replay_identical),
            yes(self.checks.worker_identical),
            yes(self.checks.resume_identical),
        );
        let _ = writeln!(out, "invariants {} violated", self.invariants.len());
        for v in &self.invariants {
            let _ = writeln!(out, "  {v}");
        }
        let _ = writeln!(
            out,
            "\nkernel   {} ms for {} resident minutes, {} actions per 1k resident minutes",
            self.kernel.advance_ms,
            self.kernel.resident_minutes,
            round(self.kernel.actions_per_1k_resident_minutes),
        );
        let _ = writeln!(
            out,
            "{} us evaluate and {} us commit per decision",
            round(self.kernel.evaluate_us_per_decision),
            round(self.kernel.commit_us_per_decision),
        );
        let _ = writeln!(
            out,
            "output   {} completions, {} decisions, {} crossings, {} dropped events",
            self.completions, self.decisions, self.crossings, self.dropped_events,
        );
        let _ = writeln!(
            out,
            "social   {} talks, {} assists, {} declines, {} interruptions, {} trust changes, {} reports, {} reroutes",
            self.social.talk,
            self.social.assist,
            self.social.declined,
            self.social.interrupted,
            self.social.trust_changes,
            self.social.reports,
            self.social.reroutes,
        );
        let _ = writeln!(
            out,
            "travel   {} legs, min {} mean {} max {} minutes (leg minutes are sampled to {})",
            self.travel.legs,
            self.travel.minutes_min,
            round(self.travel.minutes_mean),
            self.travel.minutes_max,
            self.travel.granularity_minutes,
        );
        let _ = writeln!(
            out,
            "anomaly  {} stalls, {} failure loops, {} reversals, {} starved, {} isolated",
            self.anomalies.stall_episodes,
            self.anomalies.failure_loops,
            self.anomalies.reversals,
            self.anomalies.starved_residents,
            self.anomalies.isolated_residents,
        );
        let _ = writeln!(out, "budget");
        for (act, minutes) in self.activity_minutes.iter() {
            let _ = writeln!(
                out,
                "  {act:<9} {:>9} minutes {:>6.1}%",
                minutes,
                100. * self.activity_share.get(act).copied().unwrap_or_default()
            );
        }
        let _ = writeln!(out, "needs");
        for need in self.needs.iter() {
            let _ = writeln!(
                out,
                "  {:<13} residents {:>3}  peak hunger {:>4}  mean hunger {:>6.1}  hunger minutes {:>7}  unmet meals {:>5}",
                need.settlement,
                need.residents,
                need.peak_hunger,
                need.mean_hunger,
                need.hunger_minutes,
                need.unmet_meals,
            );
        }
        let _ = writeln!(
            out,
            "routine   hours 00 to 23: S most asleep, W most working, T travelling, . ordinary"
        );
        for need in self.needs.iter() {
            let day: String = self
                .routine
                .iter()
                .filter(|hour| hour.settlement == need.settlement)
                .map(glyph)
                .collect();
            let _ = writeln!(out, "  {:<13} {day}", need.settlement);
        }
        out.push_str(&self.hunger_text());
        out.push_str(&self.fabric_text());
        let _ = writeln!(
            out,
            "bonds    {} directed, {} mutual, mean strength {}, strongest {}, {} bondless, {} partners each, {} outstanding favors",
            self.bonds.bonds,
            self.bonds.mutual_bonds,
            round(self.bonds.mean_strength),
            self.bonds.strongest,
            self.bonds.bondless,
            round(self.bonds.mean_partners),
            self.bonds.outstanding_favors,
        );
        let _ = writeln!(
            out,
            "rumour   {} of {} residents carried the closure belief, peak {} at once and {} of them by hearsay, first at minute {}",
            self.spread.ever,
            self.spread.residents,
            self.spread.peak_holders,
            self.spread.peak_hearsay,
            self.spread.first_minute.unwrap_or_default(),
        );
        let _ = writeln!(
            out,
            "memory   mean {} memories and {} observations per resident, {} at the memory cap at once, {:.1}% of samples full",
            round(self.memory.mean_memories),
            round(self.memory.mean_observations),
            self.memory.at_capacity,
            self.memory.full_share * 100.,
        );
        let _ = writeln!(
            out,
            "variety  entropy mean {} median {} (min {} max {}), {} of {} on one activity",
            round(self.variety.entropy_mean),
            round(self.variety.entropy_median),
            round(self.variety.entropy_min),
            round(self.variety.entropy_max),
            self.variety.one_activity,
            self.variety.residents,
        );
        let _ = writeln!(
            out,
            "         {} activities each, {} partners each (min {} median {} max {}), {} on their own",
            round(self.variety.activities_mean),
            round(self.variety.contacts_mean),
            self.variety.contacts_min,
            round(self.variety.contacts_median),
            self.variety.contacts_max,
            self.variety.quiet,
        );
        if !self.shapes.is_empty() {
            let _ = writeln!(out, "shapes   flattest residents, hours 00 to 23");
            for shape in self.shapes.iter() {
                let _ = writeln!(
                    out,
                    "  resident {:>3} {:<13} entropy {:>4.2}  {:<8} {:>5.1}%  {}",
                    shape.resident,
                    shape.settlement,
                    shape.entropy,
                    shape.busiest,
                    shape.busiest_share * 100.,
                    shape.day,
                );
            }
        }
        if let Some(focus) = self.focus.as_ref() {
            let _ = writeln!(
                out,
                "resident {} {} {}  home room {}  work room {}",
                focus.resident,
                focus.settlement,
                if focus.is_icon { "icon" } else { "resident" },
                focus.home_room,
                focus.work_room,
            );
            let _ = writeln!(out, "  day        {}", focus.day);
            let _ = writeln!(
                out,
                "  routine    entropy {:>4.2}  {} of 32 memories and {} of 12 observations kept",
                focus.entropy, focus.memories, focus.observations,
            );
            let _ = if focus.is_icon {
                writeln!(
                    out,
                    "  needs      icons carry no hunger; fatigue {} strain {} cold {}",
                    focus.peak_fatigue, focus.peak_strain, focus.peak_cold,
                )
            } else {
                writeln!(
                    out,
                    "  needs      peak hunger {} (mean {}), {} hunger minutes, {} unmet meals, peak fatigue {} strain {} cold {}",
                    focus.peak_hunger,
                    round(focus.mean_hunger),
                    focus.hunger_minutes,
                    focus.unmet_meals,
                    focus.peak_fatigue,
                    focus.peak_strain,
                    focus.peak_cold,
                )
            };
            let _ = writeln!(
                out,
                "  social     {} bonds, {} mutual, strongest trust {}, {} conversation partners",
                focus.bonds, focus.mutual_bonds, focus.strongest_trust, focus.partners,
            );
            let _ = match focus.belief.as_ref() {
                Some(belief) => writeln!(
                    out,
                    "  belief     district {} closed = {} heard from {} ({}), confidence {}, {} minutes old",
                    belief.district,
                    belief.closed,
                    belief.heard_from,
                    if belief.by_hearsay {
                        "second hand"
                    } else {
                        "their own eyes"
                    },
                    belief.confidence,
                    belief.age_minutes,
                ),
                None => writeln!(out, "  belief     none carried"),
            };
            let why = &focus.explanation;
            let _ = writeln!(
                out,
                "  explain    {} in room {} from {} to {}, bound for {}, with {:?}",
                why.doing, focus.ended_in, why.began, why.ends, why.bound_for, why.with,
            );
            let _ = writeln!(
                out,
                "             caused by event {}: {}",
                why.cause,
                why.cause_event
                    .as_deref()
                    .unwrap_or("outside the kernel event ring"),
            );
            let _ = writeln!(out, "             scores   {}", why.scores);
            let _ = writeln!(
                out,
                "  activity   {} completed, {} failed, {} talks, {} assists, {} trips, ended {} in room {}",
                focus.completed,
                focus.failed,
                focus.talks,
                focus.assists,
                focus.travelled,
                focus.ended_doing,
                focus.ended_in,
            );
            for (activity, held) in focus.activity_minutes.iter() {
                let _ = writeln!(out, "  {activity:<12} {held:>7} minutes");
            }
            if !focus.timeline.is_empty() {
                let _ = writeln!(out, "  watched every {} minutes", focus.watch_minutes);
                for moment in focus.timeline.iter() {
                    let _ = writeln!(
                        out,
                        "  minute {:>6}  {:<8} room {:>3} bound for {:>3}  hunger {:>4} fatigue {:>5} mood {:>4} emotion {:>4}",
                        moment.minute,
                        moment.doing,
                        moment.room,
                        moment.bound_for,
                        moment.hunger,
                        moment.fatigue,
                        moment.mood,
                        moment.emotion,
                    );
                }
            }
            for finding in focus.findings.iter() {
                let _ = writeln!(
                    out,
                    "  {:<11} minute {:>7}  {}",
                    finding.kind, finding.minute, finding.detail,
                );
            }
        }
        if !self.failures.is_empty() {
            let _ = writeln!(out, "failures");
            for (reason, count) in self.failures.iter() {
                let _ = writeln!(out, "  {reason:<28} {count:>6}");
            }
        }
        if !self.findings.is_empty() {
            let _ = writeln!(
                out,
                "findings{} ({} listed)",
                if self.findings_truncated {
                    " truncated"
                } else {
                    ""
                },
                self.findings.len()
            );
            for finding in self.findings.iter() {
                let _ = writeln!(
                    out,
                    "  {:<15} resident {:>3} {:<13} minute {:>7}  {}",
                    finding.kind,
                    finding.resident.unwrap_or_default(),
                    finding.settlement.clone().unwrap_or_default(),
                    finding.minute,
                    finding.detail,
                );
            }
        }
        out
    }

    /// The per-day social fabric and ecology section: ties, tie strength, isolated
    /// residents, wildlife head counts and any flagged value.
    pub fn fabric_text(&self) -> String {
        use std::fmt::Write;
        let fabric = &self.fabric;
        let mut out = String::new();
        let _ = writeln!(
            out,
            "fabric   per day, {} residents: ties (weak/steady/strong), isolated, {}  {} of {} days flagged",
            fabric.residents,
            sim_core::ecology::SPECIES.join("/"),
            fabric.flagged_days,
            fabric.days.len(),
        );
        for d in fabric.days.iter() {
            let _ = writeln!(
                out,
                "  day {:>3}  ties {:>4} ({}/{}/{}) mean {:>5.1}  isolated {:>3}  wildlife {}/{}/{}/{}",
                d.day,
                d.ties,
                d.strength[0],
                d.strength[1],
                d.strength[2],
                d.mean_strength,
                d.isolated,
                d.wildlife[0],
                d.wildlife[1],
                d.wildlife[2],
                d.wildlife[3],
            );
            for flag in d.flags.iter() {
                let _ = writeln!(out, "    FLAG {flag}");
            }
        }
        let _ = writeln!(out, "  fabric  {}", verdict(fabric.pass));
        out
    }

    /// The hunger section on its own, as `text` prints it: the kernel's threshold,
    /// the three home-to-counter buckets, every bound with pass or fail, and the
    /// residents with the most hungry mornings.
    pub fn hunger_text(&self) -> String {
        use std::fmt::Write;
        let hunger = &self.hunger;
        let mut out = String::new();
        let _ = writeln!(
            out,
            "hunger   threshold {}, peak {}, {} hungry samples, {} of {} mornings hungry ({:.1}%)",
            hunger.threshold,
            hunger.peak_hunger,
            hunger.hungry_samples,
            hunger.hungry_mornings,
            hunger.mornings,
            hunger.hungry_morning_share * 100.,
        );
        let _ = writeln!(
            out,
            "         homes by walk to the nearest counter: near up to {} minutes, middle up to {}, far beyond",
            hunger.near_max_minutes, hunger.middle_max_minutes,
        );
        for bucket in hunger.buckets.iter() {
            let _ = writeln!(
                out,
                "  {:<7} residents {:>3}  walk {:>4} to {:>4} minutes  hungry mornings {:>5} of {:>6} ({:>5.1}%)  peak hunger {:>5}",
                bucket.bucket,
                bucket.residents,
                minutes(bucket.minutes_min),
                minutes(bucket.minutes_max),
                bucket.hungry_mornings,
                bucket.mornings,
                bucket.hungry_share * 100.,
                bucket.peak_hunger,
            );
        }
        for check in hunger.checks.iter() {
            let said = verdict(check.pass);
            let _ = writeln!(
                out,
                "  bound   {:<25} {:>9.3} against at most {:>9.3}  {}",
                check.name, check.value, check.limit, said,
            );
        }
        let _ = writeln!(out, "  bounds  {}", verdict(hunger.pass));
        let mut worst: Vec<_> = hunger
            .residents
            .iter()
            .filter(|r| r.hungry_mornings > 0)
            .collect();
        worst.sort_by(|a, b| {
            b.hungry_mornings
                .cmp(&a.hungry_mornings)
                .then(a.resident.cmp(&b.resident))
        });
        for r in worst.iter().take(3) {
            let _ = writeln!(
                out,
                "  resident {:>3} {:<13} {:<6} walk {:>4} minutes  {} of {} mornings hungry, peak {}",
                r.resident,
                r.settlement,
                r.bucket,
                minutes(r.counter_minutes),
                r.hungry_mornings,
                r.mornings,
                r.peak_hunger,
            );
        }
        out
    }
}

fn verdict(pass: bool) -> &'static str {
    if pass { "pass" } else { "FAIL" }
}

fn minutes(walk: Option<u64>) -> String {
    match walk {
        Some(minutes) => minutes.to_string(),
        None => "-".into(),
    }
}

fn yes(check: bool) -> &'static str {
    if check { "identical" } else { "DIFFERENT" }
}

fn round(value: f64) -> f64 {
    (value * 100.).round() / 100.
}
