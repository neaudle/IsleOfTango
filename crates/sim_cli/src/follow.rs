//! What `--follow NAME` picked, said before the run, and `--list-residents`.
//!
//! `narrative::resident` takes an exact name first and otherwise the first
//! name that contains the text. This module mirrors that rule only to tell the
//! reader which resident was chosen; it does not change who is followed.
use sim_core::Sim;

/// The most other matches named after the chosen one.
const SHOWN: usize = 5;
/// The most close names offered when nothing matches.
const CLOSE: usize = 3;

/// One line for stderr about how `needle` was read, or `None` for an exact
/// match. `filter` names what the text filters when no resident matches.
pub fn note(names: &[&str], needle: &str, filter: &str) -> Option<String> {
    let n = needle.to_lowercase();
    if names.iter().any(|name| name.to_lowercase() == n) {
        return None;
    }
    let matched: Vec<&str> = names
        .iter()
        .copied()
        .filter(|name| name.to_lowercase().contains(&n))
        .collect();
    if let Some((chosen, others)) = matched.split_first() {
        if others.is_empty() {
            return Some(format!("following {chosen}"));
        }
        let mut also = others[..others.len().min(SHOWN)].join(", ");
        if others.len() > SHOWN {
            also += &format!(" and {} more", others.len() - SHOWN);
        }
        return Some(format!("following {chosen} (also matched: {also})"));
    }
    let mut line = format!("no resident named {needle}; using it as a {filter}");
    let close = close_names(names, &n);
    if !close.is_empty() {
        line += &format!(" (close names: {})", close.join(", "));
    }
    Some(line)
}

/// Up to three names within a small edit distance of the text, as a whole
/// name or any one word of it, nearest first.
fn close_names<'a>(names: &[&'a str], needle: &str) -> Vec<&'a str> {
    let limit = if needle.chars().count() >= 5 { 2 } else { 1 };
    let mut near: Vec<(usize, usize, &str)> = names
        .iter()
        .enumerate()
        .filter_map(|(i, name)| {
            let lower = name.to_lowercase();
            std::iter::once(lower.as_str())
                .chain(lower.split_whitespace())
                .map(|part| distance(part, needle))
                .min()
                .filter(|&d| d <= limit)
                .map(|d| (d, i, *name))
        })
        .collect();
    near.sort();
    near.into_iter().take(CLOSE).map(|(_, _, n)| n).collect()
}

/// Levenshtein distance over characters.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diag = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let next = (row[j + 1] + 1)
                .min(row[j] + 1)
                .min(diag + usize::from(ca != *cb));
            diag = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

/// The note for this world's residents.
pub fn note_for(sim: &Sim, needle: &str, filter: &str) -> Option<String> {
    let names: Vec<&str> = sim
        .state()
        .data
        .people
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    note(&names, needle, filter)
}

/// One line per resident: the index `sim_doctor --resident` and the
/// preview's `--capture-resident` take, the name and the home settlement.
pub fn list(sim: &Sim) -> String {
    let data = &sim.state().data;
    let width = data.people.iter().map(|p| p.name.len()).max().unwrap_or(0);
    data.people
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let town = &data.settlements[data.district(p.home)].name;
            format!("{i:>3}  {:<width$}  {town}\n", p.name)
        })
        .collect()
}
