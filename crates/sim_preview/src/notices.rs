// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which of the things that happen are worth a line across the top of the
//! screen, and what the line says. Most are left to be seen.

use crate::Play;
use tango_core::game::Event;

pub fn announce(play: &mut Play, event: Event) {
    match event {
        Event::Found(i) => {
            let name = play.game.world.places[i].name;
            play.say(format!("LOGGED  \u{00b7}  {name}"));
    }
        Event::Signpost(i) => {
            let world = play.game.world.clone();
            let boards: Vec<&str> = world.signs[i].fingers.iter().map(|f| world.places[f.place].name).collect();
            play.say(format!("SIGNPOST  \u{00b7}  {}  \u{00b7}  now on the map", boards.join(", ")));
    }
        Event::Flooded => play.say("WATER IN THE ELECTRICS  \u{00b7}  hold BACKSPACE to call for recovery"),
        Event::Recovered => play.say("CARRIED BACK TO DRY GROUND  \u{00b7}  half an hour gone"),
        Event::ChargerOn if play.banner.is_none() => play.say("CHARGING"),
        Event::Slipped(i) => {
            let name = play.game.items[i].kind.name();
            play.say(format!("LOST GRIP  \u{00b7}  {name}"));
    }
        Event::FishedOut(i) => {
            let name = play.game.items[i].kind.name();
            play.say(format!("{name} FISHED OUT OF THE WATER  \u{00b7}  put back where it came from"));
    }
        Event::JettyPower(true) => play.say("SALTGRASS JETTY  \u{00b7}  charger back online"),
        Event::JettyPower(false) => play.say("SALTGRASS JETTY  \u{00b7}  charger dark"),
        Event::Met(i) => {
            let line = format!("{}  \u{00b7}  {}", play.game.people[i].name.to_uppercase(), play.game.people[i].role);
            play.say(line);
    }
        Event::Handed(who, item) => {
            let name = play.game.people[who].name.to_uppercase();
            let what = play.game.errands.iter().find(|e| e.item == item).map_or("it", |e| e.what);
            if let Some(full) = play.game.tins.iter().find(|t| t.item == item).map(|t| t.full) {
                play.say(if full { format!("{name} HAS THE DINNER TIN") } else { format!("{name} HAS THE EMPTY TIN") });
            } else if play.game.errands.iter().any(|e| e.item == item && e.find) {
                play.say(format!("{name} KNOWS IT  \u{00b7}  {what}"));
            } else {
                play.say(format!("{name} HAS THE PARCEL  \u{00b7}  {what}"));
            }
    }
        Event::Bumped(i) => {
            let name = play.game.people[i].name.to_uppercase();
            play.say(format!("RAN INTO {name}"));
    }
        Event::Righted(i) => {
            let name = play.game.people[i].name.to_uppercase();
            play.say(format!("{name} SET YOU BACK ON YOUR WHEELS"));
    }
        Event::PickedUp(e) => {
            let what = play.game.errands[e].what.to_uppercase();
            if play.game.errands[e].find {
                play.say(format!("FOUND  \u{00b7}  {what}"));
            } else {
                let name = play.game.people[play.game.errands[e].who].name.to_uppercase();
                play.say(format!("ABOARD  \u{00b7}  {what} for {name}"));
            }
    }
        Event::Boarded => {
            let ferry = play.game.ferry;
            if ferry.berth.is_some() {
                play.say(format!("ABOARD THE FERRY  \u{00b7}  sails {}  \u{00b7}  TAB passes the time", tango_core::ferry::hhmm(ferry.next.1)));
            }
    }
        Event::Sailed(east) => {
            let to = if east { tango_core::island::EAST_SLIP } else { tango_core::island::WEST_SLIP };
            play.say(format!("UNDER WAY  \u{00b7}  for {to}"));
    }
        Event::Landed(east) => {
            let at = if east { tango_core::island::EAST_SLIP } else { tango_core::island::WEST_SLIP };
            play.say(format!("RAMP DOWN  \u{00b7}  {at}"));
    }
        Event::MetBot => play.say(format!("{}  \u{00b7}  a cooler with a round of its own", tango_core::bot::NAME.to_uppercase())),
        Event::MetFlock => play.say("SORREL'S FLOCK  \u{00b7}  eight ewes and two lambs"),
        Event::Followed => play.say("THE DARK EWE IS FOLLOWING YOU"),
        Event::Herded(_) => play.say("BACK WITH THE FLOCK"),
        // What the islanders and the other cooler do with each other is there to be seen.
        Event::Loaded(..) | Event::SetUp(_) | Event::BotAnswered => {}
        // Finished work is something to come back and find.
        Event::Finished(_) => {}
        // An answer is a wave, a nod, an arm or a shrug: something to see, not to read.
        Event::Answered(i, tango_core::people::Answer::Directions(j)) => {
            let who = play.game.people[i].name;
            let place = play.game.world.places[j].name;
            play.say(format!("{who}  ·  {place}  ·  M for map"));
    }
        Event::Answered(..) => {}
        Event::Gifted(i) => {
            let name = play.game.people[i].name.to_uppercase();
            match tango_core::wear::Keepsake::of(i) {
                Some(k) => play.say(format!("{name}  \u{00b7}  {}", k.deed())),
                None => play.say(format!("{name} PUT SOMETHING ON YOUR ROVER")),
            }
    }
        // A scrape is there to be seen on the paint.
        Event::Scuffed => {}
        Event::Broke(h) => {
            let hole = play.game.holes[h];
            if !hole.by_bot {
                let what = tango_core::walls::name(&play.game, hole.ob).to_uppercase();
                play.say(format!("THROUGH THE BOARDS  \u{00b7}  {what}"));
            }
    }
        // Who found out and who mended it are there to be seen, and on the wall's card.
        Event::Noticed(_) | Event::Mended(_) => {}
        // The rover rising on its struts and the card say it.
        Event::Tuned(_) | Event::Refitted => {}
        Event::ChargerOn | Event::ChargerOff | Event::Knock(_) | Event::Took(_) | Event::Released(_) => {}
    }
}
