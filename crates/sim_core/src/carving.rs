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
