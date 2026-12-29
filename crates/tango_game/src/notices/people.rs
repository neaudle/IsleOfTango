// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Play;
use tango_core::game::events::PeopleEvent;

pub(super) fn announce(play: &mut Play, event: PeopleEvent) {
    match event {
        PeopleEvent::Met(i) => {
            let line = format!("{}  \u{00b7}  {}", play.game.people[i].name.to_uppercase(), play.game.people[i].role);
            play.say(line);
        }
        PeopleEvent::Handed(who, item) => {
            let name = play.game.people[who].name.to_uppercase();
            let what = play.game.errands.iter().find(|e| e.item == item).map_or("it", |e| e.what);
            if let Some(full) = play.game.tins.iter().find(|t| t.item == item).map(|t| t.full) {
                play.say(if full { format!("{name} HAS THE DINNER TIN") } else { format!("{name} HAS THE EMPTY TIN") });
            } else if let Some((_, load)) = play.game.bound_for(item) {
                play.say(format!("{name}  \u{00b7}  {load}"));
            } else if play.game.errands.iter().any(|e| e.item == item && e.find) {
                play.say(format!("{name} KNOWS IT  \u{00b7}  {what}"));
            } else {
                play.say(format!("{name} HAS THE PARCEL  \u{00b7}  {what}"));
            }
        }
        // Nobody needs telling: there they go.
        PeopleEvent::Bumped(_) | PeopleEvent::Floored(_) | PeopleEvent::PutOut(..) => {}
        PeopleEvent::Righted(i) => {
            let name = play.game.people[i].name.to_uppercase();
            play.say(format!("{name} SET YOU BACK ON YOUR WHEELS"));
        }
        // They wave again. That is how anybody can tell.
        PeopleEvent::MadeUp(_) => {}
        // Finished work is something to come back and find.
        PeopleEvent::Finished(_) | PeopleEvent::Launched(_) => {}
        // A face in the lens is plain enough.
        PeopleEvent::Peered(_) => {}
        // Nor does a child in the sled need pointing out, or one in the grass behind it.
        PeopleEvent::Sledged(_) | PeopleEvent::Lifted(..) | PeopleEvent::Spilled(_) => {}
        // An arm out at it says the rest.
        PeopleEvent::Showed(..) => {}
        // An answer is a wave, a nod, an arm or a shrug: something to see, not to read.
        PeopleEvent::Answered(i, tango_core::people::Answer::Directions(j)) | PeopleEvent::Urged(i, j) => {
            let who = play.game.people[i].name;
            let place = play.game.world.places[j].name;
            play.say(format!("{who}  ·  {place}  ·  <M> for map"));
        }
        PeopleEvent::Answered(i, tango_core::people::Answer::Post(j)) => {
            let who = play.game.people[i].name;
            let place = play.game.world.places[j].name;
            play.say(format!("{who}  ·  charging post at {place}  ·  <M> for map"));
        }
        PeopleEvent::Answered(..) => {}
        PeopleEvent::Charged(i) => {
            let name = play.game.people[i].name.to_uppercase();
            play.say(format!("{name} WOUND YOU A CHARGE"));
        }
        PeopleEvent::Pushed(i) => {
            let name = play.game.people[i].name.to_uppercase();
            play.say(format!("{name} GAVE YOU A PUSH"));
        }
        PeopleEvent::Gifted(i) => {
            let name = play.game.people[i].name.to_uppercase();
            match play.game.wear.latest_from(i) {
                Some(k) => play.say(format!("{name}  \u{00b7}  {}", k.deed())),
                None => play.say(format!("{name} PUT SOMETHING ON YOUR ROVER")),
            }
        }
    }
}
