//! The words of the island wiki. One page for every named place, written
//! the way the island would write it: short, by people who go there.
//!
//! `[[Name]]` links another page; `[[Name|words]]` shows other words.
//! `afar` is all that can be said from a distance, `body` wants a visit,
//! and `tin` is what the notebook under the cairn adds. A link on a part
//! the visitor can read is how the next name comes up.
use bevy::math::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Settlement,
    Works,
    Hill,
    Shore,
    Water,
    Common,
    Custom,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Settlement => "Settlement",
            Kind::Works => "Old works",
            Kind::Hill => "High ground",
            Kind::Shore => "Shore",
            Kind::Water => "Open water",
            Kind::Common => "Common ground",
            Kind::Custom => "Custom",
        }
    }
}

pub struct Page {
    /// The place's name on the map, exactly.
    pub title: &'static str,
    pub kind: Kind,
    /// Metres within which the visitor is there.
    pub reach: f32,
    /// Metres from which it can be made out.
    pub sight: f32,
    /// Where the cairn stands from the middle of the place (east, south),
    /// for the places that have one.
    pub cairn: Option<Vec2>,
    pub afar: &'static str,
    pub body: &'static [&'static str],
    /// What the driver of a bot wants to know.
    pub wheels: &'static str,
    pub tin: &'static str,
}

/// The page about the custom itself; it has no place.
pub const TINS: &str = "The tins";
/// Where a visitor's connection comes in, and so the first page there is.
pub const HOME: &str = "Kettle Reach";

pub const PAGES: &[Page] = &[
    Page {
        title: "Kettle Reach",
        kind: Kind::Settlement,
        reach: 420.,
        sight: 3500.,
        cairn: None,
        afar: "Painted roofs on the low ground above a long pier. The biggest settlement on the west of the island.",
        body: &[
            "The west town, and the one most visitors see first. The pier is Crosswind Harbor; the launches for [[Lantern Bay]] and [[Kittiwake Island]] lie there, and the freighter when it comes.",
            "Lunch is at the Hall yard, under the Loft, whether or not you were asked. The gulls know the hour as well as anyone.",
            "The hill behind the town with the stump on top is [[Radar Mast Hill]]. People who say they can see their house from it are usually pointing at somebody else's.",
            "The long road east starts at the Market walk. A pickup stands there most mornings; if it is going your way, it stops. It goes out past the [[Magazine Tunnels]] to the quarry at [[Basalt Cut]].",
            "Cod, shellfish and salt come in from the [[South Shoals]]. The cable on every reel in town came out of the relay yard: see [[Reach Relay Salvage]].",
        ],
        wheels: "Made roads and level ground. The easiest driving on the island.",
        tin: "",
    },
    Page {
        title: "Lantern Bay",
        kind: Kind::Settlement,
        reach: 420.,
        sight: 3500.,
        cairn: None,
        afar: "A town round a sheltered bay on the east side, with a pier and a market roof.",
        body: &[
            "The east town. It has the bakery, the forge, the inn and the Council, and will tell you so.",
            "The launch from [[Kettle Reach]] comes in at the pier walk; the one for [[Kittiwake Island]] leaves from the same boards.",
            "Seals haul out on Lantern strand and do not move for anybody. After dark there are lanterns stood along it, which is where the name comes from, or else the name came first. This has been argued about.",
            "Three small places hang off the Bay road and count themselves separate: the road crew at [[Alder Cut]], the two houses at [[Switchback]] and the driftwood people at [[Driftbank]].",
            "North of town, an afternoon's walk, are the [[Hot Springs]]. East, the road runs out at the [[Old Airstrip]] and the track carries on to [[Storm Cape Light]].",
            "Inside the town: the [[Bay Installation Stores]], the [[Bay Radio Bench]] and, up behind the houses, the [[Bay Tundra Patch]].",
        ],
        wheels: "Made roads in town, and the bot's own depot. Everything else on this page is a drive from here.",
        tin: "",
    },
    Page {
        title: "Storm Cape Light",
        kind: Kind::Settlement,
        reach: 300.,
        sight: 6000.,
        cairn: None,
        afar: "A banded tower with a white wall round its yard, at the east end of everything. Lit at dusk and in fog.",
        body: &[
            "The lighthouse station. The keepers and the assistants live inside the limewashed wall, eat in the keepers' mess and take turns with the lamp.",
            "The lamp is lit at dusk, in fog, and whenever a keeper is up there seeing to it. If the tower is dark at night, the station is short of a signal lamp and somebody is having a bad week.",
            "The fog signal house still has its horn. It is sounded on the keepers' say and nobody else's.",
            "The cape itself, [[Storm Cape]], is the rocks beyond the tower: nearly two kilometres further on and a good deal lower.",
        ],
        wheels: "A long gravel track from the airstrip, open to the wind the whole way.",
        tin: "",
    },
    Page {
        title: "Kittiwake Island",
        kind: Kind::Settlement,
        reach: 320.,
        sight: 5000.,
        cairn: None,
        afar: "A small island to the south with a hill on its east side and a few roofs by a landing. A mast with a windsock.",
        body: &[
            "Three cottages, a store, a hall, a boatshed and a smokehouse. Everyone on it can name everyone on it.",
            "The hill is the Rise and it ends in cliffs on the weather side. The landing is in the cove on the west, which is the only sensible place for one.",
            "The weather hut keeps the tide, the glass and the mast. The sock on the mast points the way the wind is really blowing, which is more than can be said for the forecast.",
            "Halibut comes from the [[Kittiwake Outer Water]] and goes into the smokehouse; what comes out goes over on the launch to [[Lantern Bay]].",
        ],
        wheels: "By launch only. Not much road when you get there.",
        tin: "",
    },
    Page {
        title: "Alder Cut",
        kind: Kind::Settlement,
        reach: 220.,
        sight: 2500.,
        cairn: None,
        afar: "A yard with a big shed and a few roofs beside the road, a little way out of Lantern Bay.",
        body: &[
            "The road crew's yard. The grader lives in the shed and the crew live round it.",
            "If a stretch of gravel on the east side is smooth, they have been along it lately. If it is not, they know, and telling them does not help.",
            "They eat in their own kitchen and walk in to [[Lantern Bay]] when they want anything else.",
        ],
        wheels: "On the road. The yard is a good place to turn round.",
        tin: "",
    },
    Page {
        title: "Driftbank",
        kind: Kind::Settlement,
        reach: 220.,
        sight: 2500.,
        cairn: None,
        afar: "Low houses and a long shed above a beach thick with pale timber.",
        body: &[
            "A landing, a galley, a sorting shed and the houses of the people who work the [[Driftbank strand]].",
            "Everything the sea brings is carried up and sorted: sound timber, firewood, and a third heap nobody has a name for.",
            "A burn comes down beside the houses and reaches the sea here. There is a ford.",
        ],
        wheels: "A side road off the Bay road. Soft going beyond the landing.",
        tin: "",
    },
    Page {
        title: "Switchback",
        kind: Kind::Settlement,
        reach: 200.,
        sight: 2500.,
        cairn: None,
        afar: "Two houses and a fuel shed where the road doubles back on the hill above Lantern Bay.",
        body: &[
            "Stone House, Bank Cottage, a kitchen between them and the fuel shed. The road turns back on itself here, which is all the name means.",
            "Anything going up the hill with a load stops in the yard first, to think about it.",
            "They are part of [[Lantern Bay]] when it suits them.",
        ],
        wheels: "The bend is tighter than it looks, and steeper in the wet.",
        tin: "",
    },
    Page {
        title: "Mast Landing",
        kind: Kind::Settlement,
        reach: 260.,
        sight: 3000.,
        cairn: None,
        afar: "A few roofs in a yard on the west shore, under the hill, with old concrete doors in the bank behind.",
        body: &[
            "Where the mast for [[Radar Mast Hill]] came ashore, a length at a time. Two rusted rails still run from the yard down into the sand.",
            "Three households, a kitchen and the relay hut. The relay keeper logs the hour the freighter shows off the west coast, and has every one written down since the old mast fell.",
            "The magazines in the bank are older than the houses. One of them grows greens under violet lamps: see [[Landing magazine]].",
            "The stack you can see out to sea on a clear day is the [[West Stack]].",
        ],
        wheels: "A track round the foot of the hill from Kettle Reach. Long, and nobody about.",
        tin: "",
    },
    Page {
        title: "Radar Mast Hill",
        kind: Kind::Hill,
        reach: 260.,
        sight: 7000.,
        cairn: Some(Vec2::new(14., 9.)),
        afar: "The hill behind Kettle Reach. Something stands on the top of it, or used to.",
        body: &[
            "Nearly six hundred metres, and the first thing a boat sees of the west. The mast lies where it fell. Its stays have been coiled and hung up tidily by someone.",
            "The hut floor still has the bolt holes of the equipment racks, in rows. People eat their sandwiches on it with the whole west coast below them.",
            "From the top the freighter can be seen an hour before it reaches harbor, which is why there is always somebody who knew it was coming.",
            "The mast was landed on the shore below, at [[Mast Landing]], and hauled up in pieces.",
        ],
        wheels: "Steep on every side. The ridge trail from town is the kindest way and it is not kind.",
        tin: "The notebook is mostly dates and the one word “freighter”, in different hands.",
    },
    Page {
        title: "Magazine Tunnels",
        kind: Kind::Works,
        reach: 180.,
        sight: 2200.,
        cairn: Some(Vec2::new(-16., 12.)),
        afar: "Dark doorways in a hillside east of Kettle Reach, off the long road.",
        body: &[
            "A row of bays driven into the hill, with a number painted over each. One bay is bricked up. Nobody now living saw it done.",
            "The tunnels breathe: cold air comes out of them on a warm day. Children are told this is the hill sleeping and adults are not told anything.",
            "Somebody stores potatoes in the first bay, in neat sacks. They come down the road from [[Basalt Cut]].",
        ],
        wheels: "On the long road from the Market walk. The pickup passes the door.",
        tin: "Several people have written how far in they went. The distances do not agree.",
    },
    Page {
        title: "Basalt Cut",
        kind: Kind::Works,
        reach: 240.,
        sight: 2600.,
        cairn: Some(Vec2::new(22., -10.)),
        afar: "A notch in the high ground with stepped walls, where the long road from Kettle Reach ends.",
        body: &[
            "The quarry. The walls are columns as regular as organ pipes, and a line of drill holes runs along one of them where somebody once meant to take a great deal more.",
            "Stone leaves here on a hand cart and the cart is wheeled back empty. On the brae below, now and then, the cart leaves by itself.",
            "The cut holds the cold; there is old snow in the bottom of it into summer. Halfway along, a spring comes out of the wall and vanishes into the scree.",
            "Potatoes are grown on the made ground at the mouth, which surprises everyone once.",
            "The peak that fills the sky to the east is [[Needle Peak]].",
        ],
        wheels: "Gravel to the gate, a long climb. Come down slower than you went up.",
        tin: "",
    },
    Page {
        title: "Needle Peak",
        kind: Kind::Hill,
        reach: 380.,
        sight: 16000.,
        cairn: Some(Vec2::new(6., 4.)),
        afar: "The mountain in the middle of the island. It can be seen from nearly everywhere and makes most of the weather.",
        body: &[
            "Fourteen hundred metres. From the top the settlements are no bigger than crumbs, and the surf draws a white line right round the island.",
            "A ring of rusted bolts in the rock is all that is left of a lookout post. On the north side old snow lies in the gullies all year, grey with blown grit.",
            "The cairn on the summit holds a tin with a notebook in it. It is the oldest of [[The tins]] and the reason for the others.",
            "North of it the land runs down to the [[Cape Gun Battery]]. East, in its own bowl, is [[Crater Lake]].",
        ],
        wheels: "No road and no track. People go up on their feet, take a night over it, and say so beforehand.",
        tin: "The first pages are too faded to read. Somebody has copied the names they could make out onto the inside of the lid.",
    },
    Page {
        title: "Crater Lake",
        kind: Kind::Hill,
        reach: 520.,
        sight: 5000.,
        cairn: Some(Vec2::new(-30., 26.)),
        afar: "A dark round lake in a bowl high on the east shoulder of the mountain.",
        body: &[
            "The lake lies flat and dark in its bowl and throws voices back. At one corner the water is warm, where bubbles come up through the gravel.",
            "An upturned boat lies in the grass on the east shore, too heavy to have been carried up by anyone sensible.",
            "Somebody built a stone windbreak years ago, and every party since has added a course. It is nearly a wall.",
            "Crowberries on the rim in autumn. People camp here; the way up and down is by [[Needle Peak]]'s shoulder or from the [[Hot Springs]] side.",
        ],
        wheels: "High, rough and a long way from a charge. The rim is the steep part.",
        tin: "",
    },
    Page {
        title: "Cape Gun Battery",
        kind: Kind::Works,
        reach: 240.,
        sight: 3000.,
        cairn: Some(Vec2::new(18., 14.)),
        afar: "Concrete rings on a cliff top on the north coast, a long way from any roof.",
        body: &[
            "Empty gun pits on the cliff. Turf has grown over the rails the shells once ran on, and sheep shelter in the pits.",
            "A stencilled arrow on the concrete still points to a shelter that fell in long ago.",
            "In the lee of the last pit somebody keeps a neat woodpile and a kettle. Parties who have camped there have never seen who.",
            "It looked north. There is nothing north.",
        ],
        wheels: "Open ground from the mountain's foot. The cliff edge is not fenced.",
        tin: "One entry, repeated every few weeks in the same hand, only says “Wood is dry. Help yourself. Put the kettle back.”",
    },
    Page {
        title: "Old Airstrip",
        kind: Kind::Works,
        reach: 420.,
        sight: 3500.,
        cairn: Some(Vec2::new(60., 40.)),
        afar: "A long grey strip laid dead straight across the flat ground east of Lantern Bay.",
        body: &[
            "A runway and a hardstand. Lupins have split the surface into plates, and each plate has its own puddle.",
            "A windsock frame still turns on its post with nothing on it. At the far end the tail of an aeroplane stands in the grass, and the gulls use it.",
            "People pace it from one end to the other and argue about how long it is. This page will not settle it.",
            "The start cart that used to kick the patrol planes' engines over is said to be sunk in the heather somewhere off the strip.",
            "The track east goes on to [[Storm Cape Light]]. South-east, along the shore, is the [[South Pillbox Line]].",
        ],
        wheels: "The one place on the island you can find out how fast the bot goes. Mind the plates.",
        tin: "",
    },
    Page {
        title: "South Pillbox Line",
        kind: Kind::Works,
        reach: 260.,
        sight: 2400.,
        cairn: Some(Vec2::new(-12., -14.)),
        afar: "Small concrete boxes spaced along the south-east shore.",
        body: &[
            "Each pillbox looks at the next along the shore, like people in a queue. The sea has taken the last two.",
            "One has a door hung on rope hinges and a bunk inside, swept clean.",
            "Initials and a date were cut into the concrete of the third while it was still wet. The date is the only one on the island nobody argues with.",
            "Off the shore here are the [[Ribbon Beds]].",
        ],
        wheels: "Tracks between the boxes. Turf, then shingle, then wet.",
        tin: "",
    },
    Page {
        title: "Hot Springs",
        kind: Kind::Common,
        reach: 140.,
        sight: 1800.,
        cairn: Some(Vec2::new(-22., 16.)),
        afar: "Steam off a hillside north of Lantern Bay, and a small hut.",
        body: &[
            "Three pools, one above another. The top one is hottest and whoever gets there first has it.",
            "The changing hut is the end of an old military hut, and someone long ago painted a fox on its door.",
            "Below the bottom pool the stream runs warm for a hundred paces, and the grass there stays green into the snow.",
            "Names and dates are scratched into the bench by the middle pool, the oldest too worn to read.",
            "Drinking water for [[Lantern Bay]] is drawn off above the pools, not below. Everyone is very clear about that.",
        ],
        wheels: "A walk for people. For wheels, a climb over open ground with a soft patch below the stream.",
        tin: "",
    },
    Page {
        title: "Storm Cape",
        kind: Kind::Shore,
        reach: 260.,
        sight: 3000.,
        cairn: Some(Vec2::new(-20., 6.)),
        afar: "The low rocks at the island's east end, out beyond the lighthouse.",
        body: &[
            "The end of the island. Everything the sea is finished with fetches up here first, and the best driftwood is taken off these rocks before it ever reaches [[Driftbank]].",
            "In an easterly the spray comes over the whole point and the keepers at [[Storm Cape Light]] can hear it indoors.",
            "There is nothing to do here but look, and people walk two hours to do it.",
        ],
        wheels: "Rock and wrack. Go on foot from where the turf stops.",
        tin: "",
    },
    Page {
        title: "West Stack",
        kind: Kind::Shore,
        reach: 320.,
        sight: 6000.,
        cairn: Some(Vec2::new(40., 10.)),
        afar: "A tall rock standing in the sea off the far west shore. White on top.",
        body: &[
            "The stack is white with birds from top to tide line, and the noise of it carries a mile inland.",
            "A rusted winch stands above the landing, its cable long gone. Nobody remembers what was landed.",
            "Burrows riddle the turf at the cliff top, and it gives underfoot like a mattress.",
            "The nearest roof is [[Mast Landing]], and they are used to being asked the way.",
        ],
        wheels: "The cliff-top turf is undermined. Keep the bot off it; lie down and look.",
        tin: "",
    },
    Page {
        title: "South Shoals",
        kind: Kind::Water,
        reach: 420.,
        sight: 3500.,
        cairn: None,
        afar: "Broken water off the coast south of Kettle Reach, with boats working it.",
        body: &[
            "The cod ground, the shellfish beds and the salt works' water, all in one stretch of shallows. Most of what [[Kettle Reach]] eats starts here.",
            "The ribs of a wooden boat stand out of the sand at low water. Glass floats still wash in after a southerly, green and thick as bottle ends.",
            "Seals haul out on the far bar and watch anyone who watches them.",
        ],
        wheels: "It is the sea. The beach above it is firm at low water.",
        tin: "",
    },
    Page {
        title: "Ribbon Beds",
        kind: Kind::Water,
        reach: 380.,
        sight: 3000.,
        cairn: None,
        afar: "A darker patch on the sea off the south-east shore.",
        body: &[
            "Kelp, so thick that a gull can stand on it. The swell passes under it without breaking.",
            "Drying racks stand above the tide line, grey with age and still in use. A row of stones marks where somebody hauls a boat up.",
            "Cut kelp goes to the kelp shed at [[Lantern Bay]], and from there into more things than you would think.",
        ],
        wheels: "By boat. The shore above it is shingle.",
        tin: "",
    },
    Page {
        title: "Kittiwake Outer Water",
        kind: Kind::Water,
        reach: 360.,
        sight: 3000.,
        cairn: None,
        afar: "Open sea off the west of Kittiwake Island.",
        body: &[
            "Deep water, and the halibut ground. The fish are flat, patient and heavier than whoever is hauling them.",
            "The boats that work it come from [[Kittiwake Island]] and go home the same day.",
        ],
        wheels: "No.",
        tin: "",
    },
    Page {
        title: "Driftbank strand",
        kind: Kind::Shore,
        reach: 130.,
        sight: 1500.,
        cairn: None,
        afar: "A beach below Driftbank, pale with stranded timber.",
        body: &[
            "A long bank of shingle that faces the way the wood comes. After a blow there is a new tide line of it by morning.",
            "The people of [[Driftbank]] walk it at first light and mark what they mean to come back for. A mark is respected.",
        ],
        wheels: "Shingle. It will carry the bot empty and bury it loaded.",
        tin: "",
    },
    Page {
        title: "Landing magazine",
        kind: Kind::Works,
        reach: 110.,
        sight: 1200.,
        cairn: None,
        afar: "Concrete doors in the bank behind Mast Landing. One of them is lit violet.",
        body: &[
            "One magazine is lit violet day and night, and green leaves grow in it in trays. They are called bunker greens and they are better than they sound.",
            "The next is shut, and the third was bricked up before anyone now living came.",
            "It belongs to [[Mast Landing]] and they are quietly proud of it.",
        ],
        wheels: "Level in the yard.",
        tin: "",
    },
    Page {
        title: "Reach Relay Salvage",
        kind: Kind::Works,
        reach: 110.,
        sight: 900.,
        cairn: None,
        afar: "A yard of racks and reels on the east side of Kettle Reach.",
        body: &[
            "What is left of the relay station, taken down carefully and stacked by kind: cable, paper stock, linen for the clinic.",
            "Nothing here is thrown away, only not needed yet.",
            "It is part of [[Kettle Reach]], whatever the map says.",
        ],
        wheels: "In town.",
        tin: "",
    },
    Page {
        title: "Bay Installation Stores",
        kind: Kind::Works,
        reach: 100.,
        sight: 900.,
        cairn: None,
        afar: "Old storehouses near the Lantern Bay waterfront.",
        body: &[
            "The old installation's stores, and still the town's: reclaimed steel, tarred rope and sailcloth are drawn from here.",
            "What is taken is written down. The book goes back further than the building's roof does.",
            "Part of [[Lantern Bay]].",
        ],
        wheels: "In town.",
        tin: "",
    },
    Page {
        title: "Bay Radio Bench",
        kind: Kind::Works,
        reach: 100.,
        sight: 900.,
        cairn: None,
        afar: "A workroom in Lantern Bay with an aerial over it.",
        body: &[
            "Where radio spares come from, which is to say out of other radios.",
            "If something on the island speaks to something else on the island, a part of it has been across this bench.",
            "Part of [[Lantern Bay]].",
        ],
        wheels: "In town.",
        tin: "",
    },
    Page {
        title: "Bay Tundra Patch",
        kind: Kind::Common,
        reach: 110.,
        sight: 900.,
        cairn: None,
        afar: "Open heath up behind the houses of Lantern Bay.",
        body: &[
            "A piece of hillside the town has agreed to leave alone, except to pick from: berries in their season, and the grey lichen the infirmary asks for.",
            "You take what you came for and no more. Nobody enforces this and nobody needs to.",
            "Up behind [[Lantern Bay]], on the way to the [[Hot Springs]].",
        ],
        wheels: "Keep the wheels off it.",
        tin: "",
    },
    Page {
        title: TINS,
        kind: Kind::Custom,
        reach: 0.,
        sight: 0.,
        cairn: None,
        afar: "",
        body: &[
            "At a place worth the walk there is a cairn, and under the top stones a biscuit tin, and in the tin a notebook and a pencil.",
            "You sign it, with the day, and whoever came with you signs under you. You do not sign for someone who was not there. You put the tin back the way you found it.",
            "The first one is on [[Needle Peak]]. Nobody decided there should be others.",
            "This wiki copies a notebook out only after the tin has been found. Being there is not the same as finding it.",
        ],
        wheels: "A cairn is knee high and the colour of the hill. Seven metres is near enough.",
        tin: "",
    },
];

pub fn page(title: &str) -> Option<&'static Page> {
    PAGES.iter().find(|p| p.title == title)
}

/// A run of words on a page: plain, or a link to another page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Span<'a> {
    Text(&'a str),
    Link { page: &'a str, words: &'a str },
}

/// Cuts a paragraph at its links.
pub fn spans(text: &str) -> Vec<Span<'_>> {
    let mut out = vec![];
    let mut rest = text;
    while let Some(open) = rest.find("[[") {
        let Some(len) = rest[open..].find("]]") else { break };
        if open > 0 {
            out.push(Span::Text(&rest[..open]));
        }
        let inner = &rest[open + 2..open + len];
        let (page, words) = inner.split_once('|').unwrap_or((inner, inner));
        out.push(Span::Link { page, words });
        rest = &rest[open + len + 2..];
    }
    if !rest.is_empty() {
        out.push(Span::Text(rest));
    }
    out
}

/// Every page a run of paragraphs names.
pub fn links<'a>(paragraphs: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let mut out = vec![];
    for text in paragraphs {
        for span in spans(text) {
            if let Span::Link { page, .. } = span
                && !out.contains(&page)
            {
                out.push(page);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paragraph_is_cut_at_its_links() {
        assert_eq!(
            spans("Up to [[Needle Peak|the peak]] and [[Crater Lake]]."),
            vec![
                Span::Text("Up to "),
                Span::Link { page: "Needle Peak", words: "the peak" },
                Span::Text(" and "),
                Span::Link { page: "Crater Lake", words: "Crater Lake" },
                Span::Text("."),
            ]
        );
    }

    #[test]
    fn every_link_has_a_page_and_every_page_can_be_reached_from_the_first() {
        for p in PAGES {
            for l in links(p.body.iter().copied().chain([p.afar, p.tin])) {
                assert!(page(l).is_some(), "{} links to {l}, which has no page", p.title);
            }
            assert!(links([p.afar]).is_empty(), "{}: a place seen from afar names nothing yet", p.title);
        }
        let mut found = vec![HOME];
        let mut i = 0;
        while i < found.len() {
            for l in links(page(found[i]).unwrap().body.iter().copied()) {
                if !found.contains(&l) {
                    found.push(l);
                }
            }
            i += 1;
        }
        for p in PAGES {
            assert!(found.contains(&p.title), "no trail of links leads to {}", p.title);
        }
    }

    #[test]
    fn every_place_on_the_map_has_a_page() {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let d = &sim.state().data;
        for s in d.sites() {
            let p = page(&s.name).unwrap_or_else(|| panic!("{} has no page", s.name));
            assert!(p.reach > 0. && p.sight > p.reach);
        }
        for p in PAGES.iter().filter(|p| p.title != TINS) {
            assert!(d.sites().iter().any(|s| s.name == p.title), "{} is on no map", p.title);
        }
    }
}
