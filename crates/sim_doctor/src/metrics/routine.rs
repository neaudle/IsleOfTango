//! Activity histograms, day shapes and population distributions.
use super::{ResidentRoutine, RoutineHour, Variety};
use sim_core::Act;

/// Every activity the kernel can put an inhabitant in, in one fixed order so the
/// per-resident hour clock has a stable index.
pub(super) const ACTS: [Act; 14] = [
    Act::Service,
    Act::Wake,
    Act::Travel,
    Act::Sleep,
    Act::Eat,
    Act::Work,
    Act::Rest,
    Act::Personal,
    Act::Talk,
    Act::Assist,
    Act::Wait,
    Act::Fetch,
    Act::Supply,
    Act::MendBoat,
];

pub(super) fn slot(act: Act) -> usize {
    ACTS.iter().position(|candidate| *candidate == act).unwrap()
}

/// The spread of routine variety and conversation across the village. A mean alone
/// hides a village where half the inhabitants are isolated, so the tails are kept.
pub(super) fn variety(shapes: &[ResidentRoutine], activities: &[u64], contacts: &[u64]) -> Variety {
    let entropies: Vec<f64> = shapes.iter().map(|shape| shape.entropy).collect();
    Variety {
        residents: shapes.len() as u64,
        entropy_mean: mean(&entropies),
        entropy_median: median(&entropies),
        entropy_min: least(&entropies),
        entropy_max: most(&entropies),
        one_activity: entropies.iter().filter(|entropy| **entropy == 0.).count() as u64,
        activities_mean: mean(
            &activities
                .iter()
                .map(|count| *count as f64)
                .collect::<Vec<_>>(),
        ),
        activities_min: activities.iter().copied().min().unwrap_or_default(),
        activities_max: activities.iter().copied().max().unwrap_or_default(),
        contacts_mean: mean(
            &contacts
                .iter()
                .map(|count| *count as f64)
                .collect::<Vec<_>>(),
        ),
        contacts_median: median(
            &contacts
                .iter()
                .map(|count| *count as f64)
                .collect::<Vec<_>>(),
        ),
        contacts_min: contacts.iter().copied().min().unwrap_or_default(),
        contacts_max: contacts.iter().copied().max().unwrap_or_default(),
        quiet: contacts.iter().filter(|count| **count <= 1).count() as u64,
    }
}

fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

fn median(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let middle = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[middle]
    } else {
        (sorted[middle - 1] + sorted[middle]) / 2.
    }
}

fn least(values: &[f64]) -> f64 {
    values
        .iter()
        .copied()
        .min_by(|a, b| a.total_cmp(b))
        .unwrap_or(0.)
}

fn most(values: &[f64]) -> f64 {
    values
        .iter()
        .copied()
        .max_by(|a, b| a.total_cmp(b))
        .unwrap_or(0.)
}

/// One inhabitant's day shape, activity entropy and dominant activity, from the
/// minutes they spent in each activity in each hour. Shared by the flattest-resident
/// list and by `--resident`, so the two cannot drift apart.
pub(super) fn profile(hours: &[[u32; 24]; ACTS.len()]) -> (String, f64, String, f64) {
    let mut day = String::new();
    for hour in 0..24 {
        let total: u32 = hours.iter().map(|by_hour| by_hour[hour]).sum();
        let busiest = (0..ACTS.len()).max_by_key(|a| hours[*a][hour]);
        day.push(match busiest {
            Some(a) if total > 0 => mark(ACTS[a], hours[a][hour], total),
            _ => '.',
        });
    }
    let week: Vec<u64> = (0..ACTS.len())
        .map(|a| hours[a].iter().map(|minutes| *minutes as u64).sum())
        .collect();
    let total: u64 = week.iter().sum();
    let kinds = week.iter().filter(|minutes| **minutes > 0).count() as f64;
    let entropy = if total == 0 || kinds < 2. {
        0.
    } else {
        -week
            .iter()
            .filter(|minutes| **minutes > 0)
            .map(|minutes| {
                let share = *minutes as f64 / total as f64;
                share * share.ln()
            })
            .sum::<f64>()
            / kinds.ln()
    };
    let (busiest, minutes) = week
        .iter()
        .enumerate()
        .max_by_key(|(_, minutes)| *minutes)
        .map(|(a, minutes)| (format!("{:?}", ACTS[a]), *minutes))
        .unwrap_or_default();
    (
        day,
        entropy,
        busiest,
        if total == 0 {
            0.
        } else {
            minutes as f64 / total as f64
        },
    )
}

/// The dominant activity of one hour, for the compact day shape.
fn mark(act: Act, minutes: u32, total: u32) -> char {
    match act {
        Act::Sleep if minutes * 2 > total => 'S',
        Act::Work | Act::MendBoat if minutes * 2 > total => 'W',
        Act::Travel if minutes * 4 > total => 'T',
        _ => '.',
    }
}

/// The dominant activity of one settlement hour, for the compact day shape.
pub(super) fn glyph(hour: &RoutineHour) -> char {
    if hour.samples == 0 {
        '.'
    } else if hour.asleep * 2 > hour.samples {
        'S'
    } else if hour.working * 2 > hour.samples {
        'W'
    } else if hour.travelling * 4 > hour.samples {
        'T'
    } else {
        '.'
    }
}
