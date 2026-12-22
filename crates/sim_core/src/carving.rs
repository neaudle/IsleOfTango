//! A carving progresses during ordinary sessions at the resident's home table.
use super::*;
use crate::things::{Called, Instance};

pub const PIECES: [&str; 3] = ["carving-blank", "split-carving", "shallow-carving"];

impl Sim {
    pub(super) fn finish_carving(&mut self, who: Id, room: Id, started: Minute) {
        if self.s.data.people[who].home != room {
            return;
        }
        let [blank, split, relief] = PIECES.map(|key| self.s.data.item_id(key));
        let (Some(blank), Some(split), Some(relief)) = (blank, split, relief) else {
            return;
        };
        let owner = Owner::Person(who);
        let table = Place::Room(room);
        let piece = |item| {
            self.things.at(table).find(|&serial| {
                self.things.record(serial).is_some_and(|r| {
                    r.owner == owner && r.item == Some(item) && r.handler == Some(who)
                })
            })
        };
        if piece(relief).is_some() {
            return;
        }
        let from_earlier_day = |serial| {
            self.history()
                .of_object(serial)
                .map(|moment| moment.time / 1440)
                .max()
                .is_some_and(|day| day < started / 1440)
        };
        if let Some(scrap) = piece(split) {
            if from_earlier_day(scrap) {
                let made = self.spawn_object(relief, owner, table);
                self.handle(made, who);
                self.log_object_made(
                    who,
                    made,
                    "Checked the split prototype and cut a shallow relief in the spare wood".into(),
                );
            }
        } else if let Some(serial) = piece(blank) {
            if from_earlier_day(serial) {
                let name = self.s.data.items[split].name.clone();
                self.things.set::<Called>(serial, |called| called.0 = name);
                self.things
                    .set::<Instance>(serial, |item| item.0 = Some(split));
                self.log_object(
                    who,
                    None,
                    "carving-split",
                    serial,
                    table,
                    ObjectAct::Broke,
                    "Cut a deep groove across a knot. The blank split, and both pieces stayed on the table".into(),
                );
            }
        } else {
            let serial = self.spawn_object(blank, owner, table);
            self.handle(serial, who);
            self.log_object_made(
                who,
                serial,
                "Roughed out a knotted wood blank for a deep carving and set a spare piece aside"
                    .into(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_carvers_use_their_own_split_prototype_on_a_later_day() {
        let mut island = Sim::new(42, ISLAND);
        let mut control = Sim::new(42, ISLAND);
        let owners = ["Eva Holt", "Yuri Li"].map(|name| {
            island
                .s
                .data
                .people
                .iter()
                .position(|p| p.name == name)
                .unwrap()
        });
        let [blank, split, relief] = PIECES.map(|key| island.s.data.item_id(key).unwrap());
        let mut first_blanks = [None; 2];
        let mut first_splits = [None; 2];
        let mut reached_retry = [false; 2];
        for day in 1..=14 {
            island.advance(day * 1440 - 1);
            control.advance(day * 1440 - 1);
            for (n, who) in owners.into_iter().enumerate() {
                let home = island.s.data.people[who].home;
                let project = |sim: &Sim, item| {
                    sim.things()
                        .iter()
                        .find(|r| {
                            r.owner == Owner::Person(who)
                                && r.place == Place::Room(home)
                                && r.item == Some(item)
                        })
                        .map(|r| r.serial)
                };
                if let Some(serial) = project(&island, blank) {
                    first_blanks[n].get_or_insert((day, serial));
                }
                if let Some(serial) = project(&island, split) {
                    if first_splits[n].is_none() {
                        let (began, original) = first_blanks[n].unwrap();
                        assert!(began < day);
                        assert_eq!(serial, original);
                        let control_scrap = project(&control, split).unwrap();
                        control.things.remove(control_scrap);
                        control.sync_things();
                        first_splits[n] = Some(day);
                    }
                }
                if let Some(made) = project(&island, relief).filter(|_| !reached_retry[n]) {
                    assert!(first_splits[n].unwrap() < day);
                    assert!(project(&island, split).is_some());
                    assert!(project(&control, relief).is_none());
                    let scrap = project(&island, split).unwrap();
                    for serial in [scrap, made] {
                        for moment in island.history().of_object(serial) {
                            eprintln!(
                                "{} at minute {}: {}",
                                island.s.data.people[who].name, moment.time, moment.detail
                            );
                        }
                    }
                    reached_retry[n] = true;
                }
            }
            if reached_retry.into_iter().all(|reached| reached) {
                return;
            }
        }
        panic!("Both ordinary carvers should have reached the shallow retry");
    }
}
