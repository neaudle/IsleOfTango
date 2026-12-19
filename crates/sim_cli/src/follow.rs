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

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{VILLAGE, narrative};

    const NAMES: [&str; 5] = ["Lio Park", "Tao Li", "Yuri Li", "Ana Li", "Mara Fen"];

    #[test]
    fn follow_match_exact_says_nothing() {
        assert_eq!(note(&NAMES, "tao li", "stories filter"), None);
    }

    #[test]
    fn follow_match_several_names_the_choice_and_the_rest() {
        assert_eq!(
            note(&NAMES, "Li", "stories filter").as_deref(),
            Some("following Lio Park (also matched: Tao Li, Yuri Li, Ana Li)")
        );
        assert_eq!(
            note(&NAMES, "fen", "stories filter").as_deref(),
            Some("following Mara Fen")
        );
    }

    #[test]
    fn follow_match_several_caps_the_list() {
        let names = ["A1", "A2", "A3", "A4", "A5", "A6", "A7", "A8"];
        assert_eq!(
            note(&names, "a", "stories filter").as_deref(),
            Some("following A1 (also matched: A2, A3, A4, A5, A6 and 2 more)")
        );
    }

    #[test]
    fn follow_match_none_is_a_stories_filter() {
        assert_eq!(
            note(&NAMES, "Fulmar", "stories filter").as_deref(),
            Some("no resident named Fulmar; using it as a stories filter")
        );
        assert_eq!(
            note(&NAMES, "Mira", "stories filter").as_deref(),
            Some("no resident named Mira; using it as a stories filter (close names: Mara Fen)")
        );
        assert_eq!(
            note(&NAMES, "Yuri Lee", "stories filter").as_deref(),
            Some("no resident named Yuri Lee; using it as a stories filter (close names: Yuri Li)")
        );
    }

    #[test]
    fn follow_match_agrees_with_narrative_on_the_village() {
        let sim = Sim::new(42, VILLAGE);
        let people = &sim.state().data.people;
        let first = &people[0].name;
        assert_eq!(note_for(&sim, first, "stories filter"), None);
        assert_eq!(narrative::resident(&sim, first), Some(people[0].id));
        // A single letter matches several residents; the note names the one
        // narrative picks.
        let line = note_for(&sim, "a", "stories filter").unwrap();
        let chosen = narrative::resident(&sim, "a").unwrap();
        let name = &people.iter().find(|p| p.id == chosen).unwrap().name;
        assert!(
            line.starts_with(&format!("following {name} (also matched: ")),
            "{line}"
        );
        assert!(narrative::resident(&sim, "Fulmar").is_none());
        assert!(
            note_for(&sim, "Fulmar", "stories filter")
                .unwrap()
                .starts_with("no resident named Fulmar; using it as a stories filter")
        );
    }

    #[test]
    fn follow_match_list_has_a_line_per_resident() {
        let sim = Sim::new(42, VILLAGE);
        let text = list(&sim);
        let data = &sim.state().data;
        assert_eq!(text.lines().count(), data.people.len());
        let first = text.lines().next().unwrap();
        assert!(first.trim_start().starts_with("0  "), "{first}");
        assert!(first.contains(&data.people[0].name), "{first}");
        assert!(
            data.settlements
                .iter()
                .any(|t| first.trim_end().ends_with(&t.name)),
            "{first}"
        );
    }
}
