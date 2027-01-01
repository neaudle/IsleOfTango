// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Group actual spare parts into complete assemblies before offering individual mounts.
use super::{Choice, Game, ItemKind, Slot, Workshop, fitted};

/// Only offer a pair when both mounts can change together. Prefer free mounts,
/// then the part's own slot order (rear steering favours the last axle).
fn sets_for(slots: &[Slot], stock: usize, long: bool, occupied: impl Fn(Slot) -> bool) -> Vec<(&'static str, Vec<Slot>)> {
    use Slot::*;
    if stock < 2 || slots.len() < 2 { return Vec::new(); }
    let mut sets = Vec::new();
    for (name, pair) in [
        ("Front", [Wheel(0), Wheel(1)]),
        (if long { "Mid" } else { "Rear" }, [Wheel(2), Wheel(3)]),
        ("Rear", [Wheel(4), Wheel(5)]),
        ("Sides", [Left, Right]),
        ("High", [HighLeft, HighRight]),
        ("Wings", [WingLeft, WingRight]),
    ] {
        if pair.iter().all(|s| slots.contains(s)) {
            sets.push((name, pair.to_vec()));
        }
    }
    sets.sort_by_key(|(_, pair)| (
        pair.iter().filter(|&&s| occupied(s)).count(),
        slots.iter().position(|s| pair.contains(s)),
    ));
    // Finish a whole wheel change even when some tyres already match.
    // A spare tail fitting stays optional when fitting a pair on the sides.
    if stock >= slots.len() && (slots.iter().all(|s| matches!(s, Wheel(_))) || slots.len() > 2)
        && !sets.iter().any(|(_, pair)| pair.len() == slots.len()) {
        sets.insert(0, ("All", slots.to_vec()));
    }
    sets
}

impl Workshop {
    pub(super) fn choices(game: &Game) -> Vec<Vec<Choice>> {
        let mut choices = Vec::new();
        let fitted: Vec<_> = fitted(&game.items).collect();
        let on = |slot| fitted.iter().find(|(_, s, _)| *s == slot).map(|(_, _, k)| *k);
        let label = |slot: Slot| match slot {
            Slot::Wheel(2 | 3) if game.rover.spec.links > 0 => slot.name().replace("rear-", "middle "),
            _ => slot.name().replace('-', " "),
        };
        let loose: Vec<_> = game.workshop_parts().collect();
        let frame = loose.iter().copied().find(|&j| game.items[j].kind == ItemKind::LadderFrame && on(Slot::Frame).is_none());
        for (n, &i) in loose.iter().enumerate() {
            let kind = game.items[i].kind;
            if loose[..n].iter().any(|&j| game.items[j].kind == kind) {
                continue;
            }
            let mut slots: Vec<_> = game.slots_for(i).filter(|&s| on(s) != Some(kind)).collect();
            slots.sort_by_key(|&s| on(s).is_some());
            let matching = loose.iter().copied().filter(|&j| game.items[j].kind == kind);
            // Offer each complete rear assembly the available hardware can make.
            if kind.is_wheel() && let (Some(frame), Some(other)) = (frame, matching.clone().nth(1)) {
                choices.push(Choice {
                    location: String::new(),
                    name: format!("Frame with 2 {}S", kind.name()),
                    kind: ItemKind::LadderFrame,
                    order: vec![(Slot::Frame, Some(frame)), (Slot::Wheel(4), Some(i)), (Slot::Wheel(5), Some(other))],
                });
            }
            // Build each side from what is already there, then offer both
            // together if the loose wheels stretch that far.
            slots.retain(|s| !matches!(s, Slot::Twin(_)));
            if matches!(kind, ItemKind::RoadWheel | ItemKind::BushWheel) {
                let mut both = Vec::new();
                for (hub, side) in [(2, Slot::Left), (3, Slot::Right)] {
                    let outer = Slot::Twin(hub);
                    if on(side).is_some() || on(outer).is_some() { continue; }
                    let mut order = vec![(outer, Some(i))];
                    if on(Slot::Wheel(hub)) != Some(kind) {
                        let Some(other) = matching.clone().nth(1) else { continue };
                        order.push((Slot::Wheel(hub), Some(other)));
                    }
                    both.extend(order.iter().map(|&(s, _)| s));
                    choices.push(Choice { location: label(outer), name: format!("Double {}", kind.name()), kind, order });
                }
                if both.contains(&Slot::Twin(2)) && both.contains(&Slot::Twin(3)) && matching.clone().count() >= both.len() {
                    let order = both.into_iter().zip(matching.clone().map(Some)).collect();
                    choices.push(Choice { location: "Both".into(), name: "Double both sides".into(), kind, order });
                }
            }
            let stock: Vec<_> = matching.collect();
            let sets = sets_for(&slots, stock.len(), game.rover.spec.links > 0, |s| on(s).is_some());
            for (label, mounts) in sets {
                let order: Vec<_> = mounts.into_iter().zip(stock.iter().copied().map(Some)).collect();
                choices.push(Choice { location: label.into(), name: format!("Fit {} x {}", order.len(), kind.name()), kind, order });
            }
            for slot in slots {
                let name = format!("Fit {}", kind.name());
                choices.push(Choice { name, location: label(slot), kind, order: vec![(slot, Some(i))] });
            }
        }
        // Offer the extension before its wheels, and sets before singles.
        choices.sort_by_key(|c| (c.kind != ItemKind::LadderFrame, c.twin(), std::cmp::Reverse(c.order.len())));
        let mut removable: Vec<_> = game.could_strip().map(|(i, _)| i).collect();
        removable.sort_by_key(|&i| game.items[i].fitted != Some(Slot::Frame));
        for i in removable {
            let it = &game.items[i];
            let slot = it.fitted.unwrap();
            let mut order = vec![(slot, None)];
            if slot == Slot::Frame {
                order.extend(fitted.iter().copied().filter(|(_, s, _)| s.on_extension()).map(|(_, s, _)| (s, None)));
            }
            let name = if slot == Slot::Frame && order.iter().any(|(s, _)| matches!(s, Slot::HighLeft | Slot::HighRight)) {
                "Store frame and gear".into()
            } else if order.len() > 1 {
                "Store frame with wheels".into()
            } else {
                format!("Store {}", it.kind.name())
            };
            choices.push(Choice { name, location: label(slot), kind: it.kind, order });
        }
        let mut groups: Vec<Vec<Choice>> = Vec::new();
        for choice in choices {
            let remove = choice.removing();
            let same = |g: &[Choice]| {
                if remove { g[0].removing() }
                else { choice.kind != ItemKind::LadderFrame && g[0].kind == choice.kind && !g[0].removing() && g[0].twin() == choice.twin() }
            };
            if let Some(group) = groups.iter_mut().find(|g| same(g)) {
                group.push(choice);
            } else {
                groups.push(vec![choice]);
            }
        }
        groups
    }

}
